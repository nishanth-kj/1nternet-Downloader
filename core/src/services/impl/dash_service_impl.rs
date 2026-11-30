use crate::exception::{DownloadException, IdmException, Result};
use crate::services::{DashPlan, DashServiceTrait, DashTrack};
use roxmltree::Node;
use url::Url;

/// Manifest parsing for DASH downloads (the download runs in DownloadServiceImpl).
#[derive(Debug, Default, Clone, Copy)]
pub struct DashServiceImpl;

fn unsupported(msg: &str) -> IdmException {
    IdmException::Download(DownloadException::Unsupported(msg.to_string()))
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name)
}

fn children<'a, 'i>(n: Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// ISO 8601 duration "PT1H2M3.5S" -> seconds.
fn iso_duration(s: &str) -> Option<f64> {
    let t = s.trim().strip_prefix("PT").or_else(|| s.trim().strip_prefix('P').map(|r| r.trim_start_matches('T')))?;
    let (mut total, mut num) = (0.0, String::new());
    for c in t.chars() {
        match c {
            'H' => total += num.parse::<f64>().ok()? * 3600.0,
            'M' => total += num.parse::<f64>().ok()? * 60.0,
            'S' => total += num.parse::<f64>().ok()?,
            _ => {
                num.push(c);
                continue;
            }
        }
        num.clear();
    }
    Some(total)
}

/// Fills $RepresentationID$, $Bandwidth$, $Number$, $Time$ (with optional %0Nd) and $$.
fn fill(template: &str, rep_id: &str, bandwidth: &str, number: u64, time: u64) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('$') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('$') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let token = &after[..end];
        let (name, fmt) = token.split_once('%').map(|(n, f)| (n, Some(f))).unwrap_or((token, None));
        let value = match name {
            "" => "$".to_string(),
            "RepresentationID" => rep_id.to_string(),
            "Bandwidth" => bandwidth.to_string(),
            "Number" | "Time" => {
                let v = if name == "Number" { number } else { time };
                match fmt.and_then(|f| f.strip_prefix('0')).and_then(|w| w.trim_end_matches('d').parse::<usize>().ok()) {
                    Some(width) => format!("{:0width$}", v, width = width),
                    None => v.to_string(),
                }
            }
            _ => format!("${}$", token),
        };
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// BaseURL chain: manifest URL, then MPD / Period / AdaptationSet / Representation BaseURLs.
fn base_for(manifest_url: &str, nodes: &[Node]) -> Option<Url> {
    let mut base = Url::parse(manifest_url).ok()?;
    for n in nodes {
        if let Some(b) = child(*n, "BaseURL").and_then(|b| b.text()) {
            base = base.join(b.trim()).ok()?;
        }
    }
    Some(base)
}

/// SegmentTemplate / SegmentList from the representation, else inherited from the set.
fn segment_info<'a, 'i>(rep: Node<'a, 'i>, set: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    child(rep, name).or_else(|| child(set, name))
}

fn track(manifest_url: &str, mpd: Node, period: Node, set: Node, rep: Node, total_secs: f64) -> Result<DashTrack> {
    let base = base_for(manifest_url, &[mpd, period, set, rep]).ok_or_else(|| unsupported("bad manifest address"))?;
    let join = |u: &str| base.join(u).map(|x| x.to_string()).map_err(|_| unsupported("bad segment address"));
    let rep_id = rep.attribute("id").unwrap_or("");
    let bandwidth = rep.attribute("bandwidth").unwrap_or("0");

    if let Some(tpl) = segment_info(rep, set, "SegmentTemplate") {
        let media = tpl.attribute("media").ok_or_else(|| unsupported("segment template without media"))?;
        let init = tpl.attribute("initialization").map(|i| join(&fill(i, rep_id, bandwidth, 0, 0))).transpose()?;
        let start: u64 = tpl.attribute("startNumber").and_then(|s| s.parse().ok()).unwrap_or(1);
        let timescale: f64 = tpl.attribute("timescale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut segments = Vec::new();
        if let Some(timeline) = child(tpl, "SegmentTimeline") {
            let (mut t, mut number) = (0u64, start);
            for s in children(timeline, "S") {
                if let Some(st) = s.attribute("t").and_then(|v| v.parse().ok()) {
                    t = st;
                }
                let d: u64 = s.attribute("d").and_then(|v| v.parse().ok()).ok_or_else(|| unsupported("timeline entry without duration"))?;
                let r: i64 = s.attribute("r").and_then(|v| v.parse().ok()).unwrap_or(0);
                if r < 0 {
                    return Err(unsupported("open-ended timelines (live streams) aren't supported"));
                }
                for _ in 0..=r {
                    segments.push(join(&fill(media, rep_id, bandwidth, number, t))?);
                    t += d;
                    number += 1;
                }
            }
        } else {
            let dur: f64 = tpl.attribute("duration").and_then(|s| s.parse().ok()).ok_or_else(|| unsupported("segment template without duration"))?;
            if total_secs <= 0.0 {
                return Err(unsupported("the stream has no total duration (live?)"));
            }
            let count = (total_secs / (dur / timescale)).ceil().max(1.0) as u64;
            for i in 0..count {
                let n = start + i;
                segments.push(join(&fill(media, rep_id, bandwidth, n, (i as f64 * dur) as u64))?);
            }
        }
        return Ok(DashTrack { init, segments });
    }
    if let Some(list) = segment_info(rep, set, "SegmentList") {
        let init = child(list, "Initialization").and_then(|i| i.attribute("sourceURL")).map(join).transpose()?;
        let segments = children(list, "SegmentURL").filter_map(|s| s.attribute("media")).map(join).collect::<Result<Vec<_>>>()?;
        return Ok(DashTrack { init, segments });
    }
    // Single file per representation (its BaseURL).
    Ok(DashTrack { init: None, segments: vec![base.to_string()] })
}

impl DashServiceTrait for DashServiceImpl {
    fn is_dash_url(&self, url: &str) -> bool {
        Url::parse(url).map(|u| u.path().to_ascii_lowercase().ends_with(".mpd")).unwrap_or(false)
    }

    fn plan(&self, manifest_url: &str, xml: &str) -> Result<DashPlan> {
        let doc = roxmltree::Document::parse(xml).map_err(|_| unsupported("not a DASH manifest"))?;
        let mpd = doc.root_element();
        if mpd.tag_name().name() != "MPD" {
            return Err(unsupported("not a DASH manifest"));
        }
        if mpd.attribute("type") == Some("dynamic") {
            return Err(unsupported("live DASH streams aren't supported"));
        }
        if mpd.descendants().any(|n| n.is_element() && n.tag_name().name() == "ContentProtection") {
            return Err(unsupported("this stream is protected (DRM); it can't be downloaded"));
        }
        let total = mpd.attribute("mediaPresentationDuration").and_then(iso_duration).unwrap_or(0.0);
        let period = child(mpd, "Period").ok_or_else(|| unsupported("the manifest has no period"))?;

        let mut best: [Option<(u64, DashTrack)>; 2] = [None, None]; // video, audio
        let mut subtitles: Vec<(String, String, String)> = Vec::new();
        for set in children(period, "AdaptationSet") {
            // Text tracks served as one file (WebVTT or TTML).
            let set_kind = set.attribute("contentType").or_else(|| set.attribute("mimeType")).unwrap_or("");
            let set_mime = set.attribute("mimeType").unwrap_or("");
            if set_kind.starts_with("text") || set_mime.starts_with("text/") || set_mime.contains("ttml") {
                if let Some(rep) = children(set, "Representation").next() {
                    let mime = rep.attribute("mimeType").unwrap_or(set_mime);
                    let ext = if mime.contains("ttml") || mime.contains("xml") { "ttml" } else { "vtt" };
                    if let Ok(t) = track(manifest_url, mpd, period, set, rep, total) {
                        if t.init.is_none() && t.segments.len() == 1 {
                            let lang: String = set
                                .attribute("lang")
                                .unwrap_or("sub")
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
                                .collect();
                            let mut label = lang.clone();
                            let mut n = 2;
                            while subtitles.iter().any(|(l, _, _)| *l == label) {
                                label = format!("{}{}", lang, n);
                                n += 1;
                            }
                            subtitles.push((label, ext.to_string(), t.segments[0].clone()));
                        }
                    }
                }
                continue;
            }
            for rep in children(set, "Representation") {
                let kind = set
                    .attribute("contentType")
                    .or_else(|| set.attribute("mimeType"))
                    .or_else(|| rep.attribute("mimeType"))
                    .unwrap_or("");
                let slot = if kind.starts_with("video") {
                    0
                } else if kind.starts_with("audio") {
                    1
                } else {
                    continue;
                };
                let bw: u64 = rep.attribute("bandwidth").and_then(|b| b.parse().ok()).unwrap_or(0);
                if best[slot].as_ref().is_none_or(|(b, _)| bw > *b) {
                    best[slot] = Some((bw, track(manifest_url, mpd, period, set, rep, total)?));
                }
            }
        }
        let [video, audio] = best;
        if video.is_none() && audio.is_none() {
            return Err(unsupported("no video or audio in the manifest"));
        }
        Ok(DashPlan { video: video.map(|v| v.1), audio: audio.map(|a| a.1), subtitles })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://cdn.example.com/v/manifest.mpd";

    #[test]
    fn template_with_number_and_padding() {
        let xml = r#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT6.0S"><Period>
          <AdaptationSet contentType="video">
            <Representation id="lo" bandwidth="100000"><SegmentTemplate timescale="1000" duration="2000" initialization="init-$RepresentationID$.m4s" media="c-$RepresentationID$-$Number%05d$.m4s" startNumber="1"/></Representation>
            <Representation id="hi" bandwidth="900000"><SegmentTemplate timescale="1000" duration="2000" initialization="init-$RepresentationID$.m4s" media="c-$RepresentationID$-$Number%05d$.m4s" startNumber="1"/></Representation>
          </AdaptationSet>
          <AdaptationSet contentType="audio"><Representation id="a" bandwidth="64000"><SegmentTemplate timescale="1" duration="2" initialization="ia.m4s" media="a$Number$.m4s"/></Representation></AdaptationSet>
        </Period></MPD>"#;
        let plan = DashServiceImpl.plan(BASE, xml).unwrap();
        let v = plan.video.unwrap();
        assert_eq!(v.init.as_deref(), Some("https://cdn.example.com/v/init-hi.m4s"));
        assert_eq!(v.segments, vec![
            "https://cdn.example.com/v/c-hi-00001.m4s",
            "https://cdn.example.com/v/c-hi-00002.m4s",
            "https://cdn.example.com/v/c-hi-00003.m4s"
        ]);
        assert_eq!(plan.audio.unwrap().segments.len(), 3);
    }

    #[test]
    fn timeline_with_time_and_repeats() {
        let xml = r#"<MPD type="static"><Period><BaseURL>media/</BaseURL><AdaptationSet mimeType="audio/mp4">
          <SegmentTemplate media="s_$Time$.m4s" initialization="init.m4s"><SegmentTimeline><S t="0" d="10" r="2"/><S d="5"/></SegmentTimeline></SegmentTemplate>
          <Representation id="1" bandwidth="1"/></AdaptationSet></Period></MPD>"#;
        let a = DashServiceImpl.plan(BASE, xml).unwrap().audio.unwrap();
        assert_eq!(a.init.as_deref(), Some("https://cdn.example.com/v/media/init.m4s"));
        let names: Vec<&str> = a.segments.iter().map(|s| s.rsplit('/').next().unwrap()).collect();
        assert_eq!(names, vec!["s_0.m4s", "s_10.m4s", "s_20.m4s", "s_30.m4s"]);
    }

    #[test]
    fn refuses_drm_and_live() {
        let drm = r#"<MPD type="static"><Period><AdaptationSet contentType="video"><ContentProtection schemeIdUri="x"/><Representation id="1" bandwidth="1"/></AdaptationSet></Period></MPD>"#;
        assert!(DashServiceImpl.plan(BASE, drm).is_err());
        let live = r#"<MPD type="dynamic"><Period/></MPD>"#;
        assert!(DashServiceImpl.plan(BASE, live).is_err());
    }

    #[test]
    fn durations_and_links() {
        assert_eq!(iso_duration("PT1H2M3.5S"), Some(3723.5));
        assert_eq!(iso_duration("PT8.0S"), Some(8.0));
        assert!(DashServiceImpl.is_dash_url("https://x.com/a/manifest.mpd?t=1"));
        assert!(!DashServiceImpl.is_dash_url("https://x.com/a/index.m3u8"));
    }

    #[test]
    fn finds_text_tracks() {
        let xml = r#"<MPD type="static" mediaPresentationDuration="PT4S"><Period>
          <AdaptationSet contentType="video"><Representation id="v" bandwidth="1"><BaseURL>v.mp4</BaseURL></Representation></AdaptationSet>
          <AdaptationSet contentType="text" mimeType="text/vtt" lang="en"><Representation id="s1"><BaseURL>subs/en.vtt</BaseURL></Representation></AdaptationSet>
          <AdaptationSet mimeType="application/ttml+xml" lang="fr"><Representation id="s2"><BaseURL>fr.ttml</BaseURL></Representation></AdaptationSet>
        </Period></MPD>"#;
        let plan = DashServiceImpl.plan(BASE, xml).unwrap();
        assert_eq!(plan.subtitles, vec![
            ("en".to_string(), "vtt".to_string(), "https://cdn.example.com/v/subs/en.vtt".to_string()),
            ("fr".to_string(), "ttml".to_string(), "https://cdn.example.com/v/fr.ttml".to_string()),
        ]);
        assert!(plan.video.is_some());
    }
}
