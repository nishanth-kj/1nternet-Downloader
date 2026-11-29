package com.nishanth_kj.internetdownloader;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.util.Log;
import android.webkit.URLUtil;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import javax.xml.parsers.DocumentBuilderFactory;
import org.json.JSONArray;
import org.json.JSONObject;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;
import org.w3c.dom.NodeList;

/**
 * RSS feeds (Settings › RSS feeds): checked about every 30 minutes. New items whose title
 * contains all the feed's words are downloaded (magnet, enclosure or link). Items present
 * when a feed is added are only remembered, not downloaded.
 */
public class RssReceiver extends BroadcastReceiver {
    static final String CHECK = "com.nishanth_kj.internetdownloader.RSS_CHECK";
    private static final String TAG = "IDR_Rss";

    @Override
    public void onReceive(Context context, Intent intent) {
        final PendingResult result = goAsync();
        final Context app = context.getApplicationContext();
        new Thread(() -> {
            try {
                checkNow(app);
            } finally {
                result.finish();
            }
        }, "rss-check").start();
    }

    /** Arms the repeating check when any feed exists, cancels it otherwise. */
    public static void schedule(Context context) {
        AlarmManager am = context.getSystemService(AlarmManager.class);
        if (am == null) return;
        Intent i = new Intent(context, RssReceiver.class).setAction(CHECK);
        PendingIntent pi = PendingIntent.getBroadcast(context, 7101, i,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        am.cancel(pi);
        if (new AppSettings(context).rssFeeds().length() == 0) return;
        am.setInexactRepeating(AlarmManager.RTC, System.currentTimeMillis() + 60_000L,
                AlarmManager.INTERVAL_HALF_HOUR, pi);
    }

    /** Reads every feed and downloads new matching items. Runs off the main thread. */
    static synchronized void checkNow(Context context) {
        AppSettings settings = new AppSettings(context);
        SharedPreferences seenPrefs = context.getSharedPreferences("rss_seen", Context.MODE_PRIVATE);
        JSONArray feeds = settings.rssFeeds();
        for (int f = 0; f < feeds.length(); f++) {
            JSONObject feed = feeds.optJSONObject(f);
            if (feed == null) continue;
            String url = feed.optString("url");
            String[] words = feed.optString("words").toLowerCase(Locale.US).trim().split("\\s+");
            try {
                List<String[]> items = parse(new String(fetch(url), StandardCharsets.UTF_8));
                Set<String> seen = new HashSet<>(seenPrefs.getStringSet(url, new HashSet<>()));
                boolean firstTime = !seenPrefs.contains(url);
                for (String[] item : items) { // {id, title, link}
                    if (!seen.add(item[0]) || firstTime) continue;
                    if (!matches(item[1], words)) continue;
                    start(context, item[2]);
                    Log.i(TAG, "Feed item downloaded: " + item[1]);
                }
                seenPrefs.edit().putStringSet(url, seen).apply();
            } catch (Exception e) {
                Log.w(TAG, "Feed failed: " + url, e);
            }
        }
    }

    static boolean matches(String title, String[] words) {
        String t = title.toLowerCase(Locale.US);
        for (String w : words) if (!w.isEmpty() && !t.contains(w)) return false;
        return true;
    }

    /** A parser for untrusted XML: DOCTYPEs (and so external entities) are refused. */
    static DocumentBuilderFactory safeFactory(String xml) throws Exception {
        if (xml.toUpperCase(Locale.US).contains("<!DOCTYPE")) {
            throw new Exception("documents with a DOCTYPE aren't accepted");
        }
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setExpandEntityReferences(false);
        f.setXIncludeAware(false);
        for (String feature : new String[] {
                "http://apache.org/xml/features/disallow-doctype-decl",
                "http://xml.org/sax/features/external-general-entities",
                "http://xml.org/sax/features/external-parameter-entities"}) {
            try {
                f.setFeature(feature, !feature.contains("external"));
            } catch (Exception ignored) {
                // Android's parser doesn't know every feature; the DOCTYPE check above still holds.
            }
        }
        return f;
    }

    /** {id, title, link} for RSS items and Atom entries. Link prefers a magnet, then an enclosure. */
    static List<String[]> parse(String xml) throws Exception {
        DocumentBuilderFactory f = safeFactory(xml);
        Document doc = f.newDocumentBuilder().parse(new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8)));
        List<String[]> out = new ArrayList<>();
        for (String tag : new String[] {"item", "entry"}) {
            NodeList list = doc.getElementsByTagName(tag);
            for (int i = 0; i < list.getLength(); i++) {
                Element e = (Element) list.item(i);
                String title = text(e, "title");
                String link = null;
                String plain = text(e, "link");
                if (plain.startsWith("magnet:")) link = plain;
                for (Node n = e.getFirstChild(); n != null && link == null; n = n.getNextSibling()) {
                    if (n instanceof Element) {
                        Element c = (Element) n;
                        if ("enclosure".equals(c.getNodeName()) && !c.getAttribute("url").isEmpty()) link = c.getAttribute("url");
                        if ("link".equals(c.getNodeName()) && !c.getAttribute("href").isEmpty()) link = c.getAttribute("href");
                    }
                }
                if (link == null && !plain.isEmpty()) link = plain;
                if (link == null) continue;
                String id = text(e, "guid");
                if (id.isEmpty()) id = text(e, "id");
                if (id.isEmpty()) id = link;
                out.add(new String[] {id, title, link});
            }
        }
        return out;
    }

    private static String text(Element e, String name) {
        for (Node n = e.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (n instanceof Element && name.equals(n.getNodeName())) return n.getTextContent().trim();
        }
        return "";
    }

    private static void start(Context context, String link) {
        File dir = AppSettings.downloadDir(context);
        if (dir == null) return;
        DownloadStore store = new DownloadStore(context);
        try {
            DownloadService.ensureRunning(context); // keeps the transfer alive
        } catch (Exception ignored) {
            // Android may refuse from the background; the app resumes it when opened
        }
        if (TorrentEngine.isTorrentSource(link)) {
            if (TorrentEngine.get().add(link, dir) >= 0) store.upsert(link, dir.getAbsolutePath(), "torrent", 1, true, 1);
            return;
        }
        String name = URLUtil.guessFileName(link, null, null);
        File target = new File(dir, name);
        for (int n = 1; target.exists(); n++) {
            int dot = name.lastIndexOf('.');
            target = new File(dir, dot > 0 ? name.substring(0, dot) + " (" + n + ")" + name.substring(dot) : name + " (" + n + ")");
        }
        int threads = new AppSettings(context).connections();
        NativeEngine.startDownload(link, target.getAbsolutePath(), threads);
        store.upsert(link, target.getAbsolutePath(), target.getName(), threads, false, 1);
    }

    private static byte[] fetch(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(15000);
        c.setReadTimeout(30000);
        c.setRequestProperty("User-Agent", "Mozilla/5.0 (Linux; Android) 1nternet Downloader");
        int code = c.getResponseCode();
        if (code < 200 || code >= 300) throw new Exception("HTTP " + code);
        try (InputStream in = c.getInputStream(); ByteArrayOutputStream buf = new ByteArrayOutputStream()) {
            byte[] b = new byte[32 * 1024];
            int n;
            while ((n = in.read(b)) > 0 && buf.size() < 5 * 1024 * 1024) buf.write(b, 0, n);
            return buf.toByteArray();
        } finally {
            c.disconnect();
        }
    }
}
