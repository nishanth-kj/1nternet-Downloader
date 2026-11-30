package com.nishanth_kj.internetdownloader;

import java.io.ByteArrayInputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.ParserConfigurationException;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

/**
 * Reads a static MPEG-DASH manifest (.mpd): the best video and best audio track of the
 * first period, each as an ordered list of URLs (initialization first). Protected (DRM)
 * and live manifests are refused. Plain Java, so it is tested on the desktop.
 */
public final class DashManifest {
    /** URLs of the video track (init first), empty if none. */
    public final List<String> video = new ArrayList<>();
    /** URLs of the audio track (init first), empty if none. */
    public final List<String> audio = new ArrayList<>();

    private DashManifest() {}

    public static boolean isDash(String url) {
        if (url == null) return false;
        String path = url.toLowerCase(Locale.US);
        int q = path.indexOf('?');
        if (q >= 0) path = path.substring(0, q);
        return path.startsWith("http") && path.endsWith(".mpd");
    }

    public static DashManifest parse(String manifestUrl, String xml) throws Exception {
        RssReceiver.rejectDoctype(xml);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        try {
            f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        } catch (ParserConfigurationException ignored) {
            // Android's parser has no such feature; rejectDoctype already refused any DOCTYPE.
        }
        f.setExpandEntityReferences(false);
        f.setXIncludeAware(false);
        f.setNamespaceAware(false);
        Document doc = f.newDocumentBuilder().parse(new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8)));
        Element mpd = doc.getDocumentElement();
        if (!"MPD".equals(local(mpd))) throw new Exception("not a DASH manifest");
        if ("dynamic".equals(mpd.getAttribute("type"))) throw new Exception("live DASH streams aren't supported");
        if (mpd.getElementsByTagName("ContentProtection").getLength() > 0) {
            throw new Exception("this stream is protected (DRM); it can't be downloaded");
        }
        double total = isoSeconds(mpd.getAttribute("mediaPresentationDuration"));
        Element period = child(mpd, "Period");
        if (period == null) throw new Exception("the manifest has no period");

        DashManifest out = new DashManifest();
        long bestVideo = -1, bestAudio = -1;
        for (Element set : children(period, "AdaptationSet")) {
            for (Element rep : children(set, "Representation")) {
                String kind = first(set.getAttribute("contentType"), set.getAttribute("mimeType"), rep.getAttribute("mimeType"));
                boolean isVideo = kind.startsWith("video");
                boolean isAudio = kind.startsWith("audio");
                if (!isVideo && !isAudio) continue;
                long bw = parseLong(rep.getAttribute("bandwidth"), 0);
                if (isVideo && bw > bestVideo) {
                    bestVideo = bw;
                    out.video.clear();
                    out.video.addAll(track(manifestUrl, new Element[] {mpd, period, set, rep}, total));
                } else if (isAudio && bw > bestAudio) {
                    bestAudio = bw;
                    out.audio.clear();
                    out.audio.addAll(track(manifestUrl, new Element[] {mpd, period, set, rep}, total));
                }
            }
        }
        if (out.video.isEmpty() && out.audio.isEmpty()) throw new Exception("no video or audio in the manifest");
        return out;
    }

    private static List<String> track(String manifestUrl, Element[] chain, double totalSecs) throws Exception {
        URL base = new URL(manifestUrl);
        for (Element e : chain) {
            Element b = child(e, "BaseURL");
            if (b != null && !b.getTextContent().trim().isEmpty()) base = new URL(base, b.getTextContent().trim());
        }
        Element set = chain[2], rep = chain[3];
        String repId = rep.getAttribute("id");
        String bw = rep.getAttribute("bandwidth");
        List<String> out = new ArrayList<>();

        Element tpl = child(rep, "SegmentTemplate");
        if (tpl == null) tpl = child(set, "SegmentTemplate");
        if (tpl != null) {
            long timescale = parseLong(tpl.getAttribute("timescale"), 1);
            long start = parseLong(tpl.getAttribute("startNumber"), 1);
            String init = tpl.getAttribute("initialization");
            String media = tpl.getAttribute("media");
            if (!init.isEmpty()) out.add(new URL(base, fill(init, repId, bw, 0, 0)).toString());
            Element timeline = child(tpl, "SegmentTimeline");
            if (timeline != null) {
                long t = 0, n = start;
                for (Element s : children(timeline, "S")) {
                    if (!s.getAttribute("t").isEmpty()) t = parseLong(s.getAttribute("t"), t);
                    long d = parseLong(s.getAttribute("d"), 0);
                    long r = parseLong(s.getAttribute("r"), 0);
                    for (long i = 0; i <= r; i++) {
                        out.add(new URL(base, fill(media, repId, bw, n++, t)).toString());
                        t += d;
                    }
                }
            } else {
                long d = parseLong(tpl.getAttribute("duration"), 0);
                if (d <= 0 || totalSecs <= 0) throw new Exception("the manifest doesn't say how many segments there are");
                long count = (long) Math.ceil(totalSecs * timescale / d);
                for (long i = 0; i < count; i++) out.add(new URL(base, fill(media, repId, bw, start + i, i * d)).toString());
            }
            return out;
        }
        Element list = child(rep, "SegmentList");
        if (list == null) list = child(set, "SegmentList");
        if (list != null) {
            Element init = child(list, "Initialization");
            if (init != null && !init.getAttribute("sourceURL").isEmpty()) out.add(new URL(base, init.getAttribute("sourceURL")).toString());
            for (Element s : children(list, "SegmentURL")) out.add(new URL(base, s.getAttribute("media")).toString());
            return out;
        }
        // One file per representation.
        out.add(base.toString());
        return out;
    }

    private static final Pattern VAR = Pattern.compile("\\$(RepresentationID|Number|Time|Bandwidth)(%0(\\d+)d)?\\$");

    static String fill(String template, String repId, String bandwidth, long number, long time) {
        Matcher m = VAR.matcher(template);
        StringBuffer sb = new StringBuffer();
        while (m.find()) {
            String v;
            switch (m.group(1)) {
                case "RepresentationID": v = repId; break;
                case "Bandwidth": v = bandwidth; break;
                case "Number": v = pad(number, m.group(3)); break;
                default: v = pad(time, m.group(3)); break;
            }
            m.appendReplacement(sb, Matcher.quoteReplacement(v));
        }
        m.appendTail(sb);
        return sb.toString().replace("$$", "$");
    }

    private static String pad(long v, String width) {
        return width == null ? Long.toString(v) : String.format(Locale.US, "%0" + Integer.parseInt(width) + "d", v);
    }

    /** "PT1H2M3.5S" -> seconds. */
    static double isoSeconds(String s) {
        if (s == null || !s.startsWith("P")) return 0;
        Matcher m = Pattern.compile("(\\d+(?:\\.\\d+)?)([DHMS])").matcher(s.substring(s.indexOf('T') >= 0 ? 0 : 0));
        double total = 0;
        boolean inTime = false;
        for (int i = 0; i < s.length(); i++) if (s.charAt(i) == 'T') inTime = true;
        while (m.find()) {
            double n = Double.parseDouble(m.group(1));
            switch (m.group(2)) {
                case "D": total += n * 86400; break;
                case "H": total += n * 3600; break;
                case "M": total += inTime ? n * 60 : 0; break;
                default: total += n; break;
            }
        }
        return total;
    }

    private static String local(Node n) {
        String name = n.getNodeName();
        int c = name.indexOf(':');
        return c >= 0 ? name.substring(c + 1) : name;
    }

    private static Element child(Element e, String name) {
        for (Node n = e.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (n instanceof Element && name.equals(local(n))) return (Element) n;
        }
        return null;
    }

    private static List<Element> children(Element e, String name) {
        List<Element> out = new ArrayList<>();
        for (Node n = e.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (n instanceof Element && name.equals(local(n))) out.add((Element) n);
        }
        return out;
    }

    private static String first(String... values) {
        for (String v : values) if (v != null && !v.isEmpty()) return v;
        return "";
    }

    private static long parseLong(String s, long fallback) {
        try {
            return s == null || s.isEmpty() ? fallback : Long.parseLong(s.trim());
        } catch (NumberFormatException e) {
            return fallback;
        }
    }
}
