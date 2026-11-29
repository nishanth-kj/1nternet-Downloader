package com.nishanth_kj.internetdownloader;

import android.net.Uri;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * yt-dlp-style YouTube resolver: InnerTube ANDROID player JSON first (plain
 * googlevideo URLs), then the watch-page {@code ytInitialPlayerResponse}.
 */
public final class YoutubeHelper {
    private YoutubeHelper() {}

    /** JS that returns the player JSON already present on a loaded watch page. */
    public static final String EXTRACT_JS =
            "(function(){try{var d=window.ytInitialPlayerResponse;"
                    + "if(!d){var h=document.documentElement?document.documentElement.innerHTML:'';"
                    + "var i=h.indexOf('ytInitialPlayerResponse');"
                    + "if(i>=0){var b=h.indexOf('{',i);if(b>=0){var depth=0;"
                    + "for(var p=b;p<h.length;p++){var c=h.charAt(p);"
                    + "if(c==='{')depth++;else if(c==='}'){depth--;if(depth===0){"
                    + "try{d=JSON.parse(h.substring(b,p+1));}catch(e){d=null;}break;}}}}}}"
                    + "return d?JSON.stringify(d):'';}catch(e){return '';}})()";

    public static boolean isWatchUrl(String url) {
        if (url == null) return false;
        String u = url.toLowerCase(Locale.US);
        if (!isVideoHost(u)) return false;
        return u.contains("/watch") || u.contains("youtu.be/") || u.contains("/shorts/")
                || u.contains("/live/") || u.contains("/embed/");
    }

    public static boolean isVideoHost(String url) {
        if (url == null) return false;
        try {
            String host = Uri.parse(url).getHost();
            if (host == null) return url.toLowerCase(Locale.US).contains("youtube")
                    || url.toLowerCase(Locale.US).contains("youtu.be");
            host = host.toLowerCase(Locale.US);
            return host.equals("youtu.be")
                    || host.equals("youtube.com")
                    || host.endsWith(".youtube.com")
                    || host.equals("youtube-nocookie.com")
                    || host.endsWith(".youtube-nocookie.com")
                    || host.equals("music.youtube.com");
        } catch (Exception e) {
            String u = url.toLowerCase(Locale.US);
            return u.contains("youtube.com") || u.contains("youtu.be");
        }
    }

    public static final class Format {
        public final String url;
        public final String title;
        public final String quality;
        public final String mime;
        public final long size;
        public final boolean progressive;

        Format(String url, String title, String quality, String mime, long size, boolean progressive) {
            this.url = url;
            this.title = title;
            this.quality = quality;
            this.mime = mime;
            this.size = size;
            this.progressive = progressive;
        }

        public String displayName() {
            String base = (title == null || title.isEmpty()) ? "YouTube" : title;
            String q = (quality == null || quality.isEmpty()) ? "" : " · " + quality;
            String ext = (mime != null && mime.startsWith("audio/")) ? ".m4a" : ".mp4";
            return sanitizeFileName(base) + q + ext;
        }
    }

    public static List<Format> parsePlayerResponse(String json, String pageTitle) {
        List<Format> out = new ArrayList<>();
        if (json == null || json.isEmpty()) return out;
        try {
            JSONObject d = new JSONObject(json);
            JSONObject details = d.optJSONObject("videoDetails");
            String title = details != null ? details.optString("title", pageTitle) : pageTitle;
            if (title == null || title.isEmpty()) title = "YouTube";
            JSONObject streaming = d.optJSONObject("streamingData");
            if (streaming == null) return out;
            collect(streaming.optJSONArray("formats"), title, true, out);
            collect(streaming.optJSONArray("adaptiveFormats"), title, false, out);
        } catch (Exception ignored) {
            // malformed player JSON
        }
        return out;
    }

    private static void collect(JSONArray arr, String title, boolean progressive, List<Format> out) {
        if (arr == null) return;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject f = arr.optJSONObject(i);
            if (f == null) continue;
            String url = f.optString("url", "");
            if (url.isEmpty()) continue;
            String quality = f.optString("qualityLabel");
            if (quality == null || quality.isEmpty()) quality = f.optString("audioQuality", "");
            String mime = f.optString("mimeType", "video/mp4");
            int semi = mime.indexOf(';');
            if (semi > 0) mime = mime.substring(0, semi);
            long size = 0;
            try {
                size = Long.parseLong(f.optString("contentLength", "0"));
            } catch (Exception ignored) {
                size = 0;
            }
            out.add(new Format(url, title, quality, mime, size, progressive));
        }
    }

    public static Format bestProgressive(List<Format> formats) {
        Format best = null;
        for (Format f : formats) {
            if (!f.progressive) continue;
            if (f.mime != null && f.mime.startsWith("audio/")) continue;
            if (best == null || height(f.quality) > height(best.quality)) best = f;
        }
        return best;
    }

    private static int height(String q) {
        if (q == null) return 0;
        Matcher m = Pattern.compile("(\\d+)").matcher(q);
        return m.find() ? Integer.parseInt(m.group(1)) : 0;
    }

    public static String findPlayerResponseJson(String html) {
        if (html == null) return null;
        int i = html.indexOf("ytInitialPlayerResponse");
        if (i < 0) return null;
        int brace = html.indexOf('{', i);
        if (brace < 0) return null;
        int depth = 0;
        int limit = Math.min(html.length(), brace + 2_000_000);
        for (int p = brace; p < limit; p++) {
            char c = html.charAt(p);
            if (c == '{') depth++;
            else if (c == '}') {
                depth--;
                if (depth == 0) return html.substring(brace, p + 1);
            }
        }
        return null;
    }

    private static final Pattern VIDEO_ID = Pattern.compile(
            "(?:v=|/embed/|/shorts/|/live/|youtu\\.be/)([A-Za-z0-9_-]{11})");

    /** 11-character video id from a watch / shorts / youtu.be URL. */
    public static String videoId(String url) {
        if (url == null || url.isEmpty()) return null;
        Matcher m = VIDEO_ID.matcher(url);
        if (m.find()) return m.group(1);
        if (url.length() == 11 && url.matches("[A-Za-z0-9_-]{11}")) return url;
        return null;
    }

    /**
     * Resolve formats: InnerTube ANDROID (unciphered URLs), then the watch HTML.
     * Safe to call off the main thread.
     */
    public static List<Format> resolveFormats(String watchUrl) {
        List<Format> out = new ArrayList<>();
        String id = videoId(watchUrl);
        if (id != null) {
            try {
                out.addAll(parsePlayerResponse(fetchInnertube(id), null));
            } catch (Exception ignored) {
                // fall through to the watch page
            }
        }
        if (bestProgressive(out) == null) {
            try {
                String html = fetchHtml(watchUrl);
                out.addAll(parsePlayerResponse(findPlayerResponseJson(html), null));
            } catch (Exception ignored) {
                // caller shows Grabber / toast
            }
        }
        return out;
    }

    /** Public InnerTube ANDROID key (embedded in the YouTube Android app). */
    private static final String ANDROID_API_KEY = "AIzaSyA8eiZmM1FaDVjRy-df2KTyQ_vz_yYM39w";
    public static final String ANDROID_UA =
            "com.google.android.youtube/20.10.38 (Linux; U; Android 11) gzip";

    private static String fetchInnertube(String videoId) throws Exception {
        JSONObject client = new JSONObject()
                .put("clientName", "ANDROID")
                .put("clientVersion", "20.10.38")
                .put("androidSdkVersion", 30)
                .put("osName", "Android")
                .put("osVersion", "11")
                .put("hl", "en")
                .put("gl", "US");
        JSONObject body = new JSONObject()
                .put("context", new JSONObject().put("client", client))
                .put("videoId", videoId)
                .put("contentCheckOk", true)
                .put("racyCheckOk", true);
        byte[] data = body.toString().getBytes(StandardCharsets.UTF_8);
        HttpURLConnection c = (HttpURLConnection) new URL("https://www.youtube.com/youtubei/v1/player").openConnection();
        c.setRequestMethod("POST");
        c.setDoOutput(true);
        c.setConnectTimeout(15_000);
        c.setReadTimeout(20_000);
        c.setRequestProperty("User-Agent", ANDROID_UA);
        c.setRequestProperty("Content-Type", "application/json");
        c.setRequestProperty("X-Goog-Api-Key", ANDROID_API_KEY);
        c.setFixedLengthStreamingMode(data.length);
        try (OutputStream os = c.getOutputStream()) {
            os.write(data);
        }
        int code = c.getResponseCode();
        InputStream in = code >= 400 ? c.getErrorStream() : c.getInputStream();
        if (in == null) throw new Exception("HTTP " + code);
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        byte[] tmp = new byte[8192];
        int n, total = 0;
        while ((n = in.read(tmp)) > 0) {
            total += n;
            if (total > 4_000_000) break;
            buf.write(tmp, 0, n);
        }
        in.close();
        c.disconnect();
        if (code >= 400) throw new Exception("HTTP " + code);
        return new String(buf.toByteArray(), StandardCharsets.UTF_8);
    }

    public static String fetchHtml(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setRequestProperty("User-Agent", BrowserGuard.DESKTOP_UA);
        c.setRequestProperty("Accept-Language", "en-US,en;q=0.9");
        c.setConnectTimeout(15000);
        c.setReadTimeout(20000);
        c.setInstanceFollowRedirects(true);
        try (InputStream in = c.getInputStream();
             ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[8192];
            int n;
            int total = 0;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
                total += n;
                if (total > 4_000_000) break;
            }
            return out.toString("UTF-8");
        } finally {
            c.disconnect();
        }
    }

    public static String sanitizeFileName(String name) {
        if (name == null || name.trim().isEmpty()) return "youtube";
        String cleaned = name.replaceAll("[\\\\/:*?\"<>|]", "_").trim();
        if (cleaned.length() > 80) cleaned = cleaned.substring(0, 80).trim();
        return cleaned.isEmpty() ? "youtube" : cleaned;
    }
}
