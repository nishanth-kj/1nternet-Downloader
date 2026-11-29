package com.nishanth_kj.internetdownloader;

import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.util.Xml;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.StringReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONObject;
import org.xmlpull.v1.XmlPullParser;

/**
 * Desktop Search tab on Android. Public JSON/RSS indexes only:
 * torrents-csv, Internet Archive, The Pirate Bay (apibay), Knaben, YTS, Nyaa,
 * Solid Torrents, plus Jackett if configured. None of the proprietary 1DM engines.
 */
public final class TorrentSearch {
    public static final String[] CATEGORIES = {
            "All", "Movies", "TV", "Music", "Games", "Anime", "Software", "Books", "Pictures"
    };
    public static final String SOURCE_SUMMARY =
            "The Pirate Bay, Knaben, torrents-csv, Internet Archive, YTS, Nyaa, Solid Torrents"
                    + " — plus Jackett if you set an address";

    private static final String TRACKERS =
            "&tr=" + Uri.encode("udp://tracker.opentrackr.org:1337/announce")
                    + "&tr=" + Uri.encode("udp://open.stealth.si:80/announce")
                    + "&tr=" + Uri.encode("udp://tracker.openbittorrent.com:6969/announce");
    private static final Pattern SIZE_PAT =
            Pattern.compile("([0-9]*\\.?[0-9]+)\\s*([KMGT]i?B)", Pattern.CASE_INSENSITIVE);

    private TorrentSearch() {}

    public static final class Hit {
        public final String title;
        public final String link;
        public final String source;
        public final String page;
        public final String published;
        public final long size;
        public final int seeders;
        public final int leechers;

        Hit(String title, String link, String source, String page, String published,
                long size, int seeders, int leechers) {
            this.title = title;
            this.link = link;
            this.source = source;
            this.page = page;
            this.published = published;
            this.size = size;
            this.seeders = seeders;
            this.leechers = leechers;
        }
    }

    public interface Callback {
        void onDone(List<Hit> hits, List<String> errors);
    }

    private interface Source {
        List<Hit> run() throws Exception;
    }

    public static void search(String query, String category, String jackettUrl, String jackettKey, Callback cb) {
        String q = query == null ? "" : query.trim();
        String cat = normCat(category);
        Handler main = new Handler(Looper.getMainLooper());
        if (q.length() < 2) {
            main.post(() -> cb.onDone(Collections.emptyList(),
                    Collections.singletonList("Type at least 2 characters")));
            return;
        }
        new Thread(() -> {
            List<String> errors = Collections.synchronizedList(new ArrayList<>());
            Map<String, Hit> unique = Collections.synchronizedMap(new LinkedHashMap<>());
            List<NamedSource> jobs = new ArrayList<>();
            jobs.add(new NamedSource("torrents-csv", () -> torrentsCsv(q, cat)));
            jobs.add(new NamedSource("Internet Archive", () -> archive(q, cat)));
            jobs.add(new NamedSource("The Pirate Bay", () -> pirateBay(q, cat)));
            jobs.add(new NamedSource("Knaben", () -> knaben(q, cat)));
            jobs.add(new NamedSource("YTS", () -> yts(q, cat)));
            jobs.add(new NamedSource("Nyaa", () -> nyaa(q, cat)));
            jobs.add(new NamedSource("Solid Torrents", () -> solidTorrents(q, cat)));
            if (jackettUrl != null && !jackettUrl.trim().isEmpty()
                    && jackettKey != null && !jackettKey.isEmpty()) {
                jobs.add(new NamedSource("Jackett",
                        () -> jackett(q, cat, jackettUrl.trim(), jackettKey.trim())));
            }
            ExecutorService pool = Executors.newFixedThreadPool(Math.min(8, jobs.size()));
            CountDownLatch latch = new CountDownLatch(jobs.size());
            for (NamedSource job : jobs) {
                pool.execute(() -> {
                    try {
                        for (Hit h : job.source.run()) unique.put(key(h), h);
                    } catch (Exception e) {
                        errors.add(job.name + ": " + brief(e));
                    } finally {
                        latch.countDown();
                    }
                });
            }
            try {
                latch.await(28, TimeUnit.SECONDS);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            pool.shutdownNow();
            List<Hit> hits = new ArrayList<>(unique.values());
            Collections.sort(hits, (a, b) -> Integer.compare(b.seeders, a.seeders));
            if (hits.size() > 250) hits = new ArrayList<>(hits.subList(0, 250));
            List<Hit> out = hits;
            main.post(() -> cb.onDone(out, errors));
        }, "torrent-search").start();
    }

    private static final class NamedSource {
        final String name;
        final Source source;
        NamedSource(String name, Source source) {
            this.name = name;
            this.source = source;
        }
    }

    private static String brief(Exception e) {
        String msg = e.getMessage();
        if (msg == null) return e.getClass().getSimpleName();
        String lower = msg.toLowerCase(Locale.US);
        if (lower.contains("failed to connect") || lower.contains("timed out") || lower.contains("timeout")) {
            return "timeout";
        }
        if (msg.length() > 42) return msg.substring(0, 42) + "…";
        return msg;
    }

    private static String key(Hit h) {
        if (h.link != null && !h.link.isEmpty()) {
            String magnet = h.link.toLowerCase(Locale.US);
            int xt = magnet.indexOf("xt=urn:btih:");
            if (xt >= 0) {
                String hash = magnet.substring(xt + 12);
                int amp = hash.indexOf('&');
                if (amp > 0) hash = hash.substring(0, amp);
                if (hash.length() >= 32) return hash;
            }
            return h.link;
        }
        return h.title + "|" + h.source;
    }

    private static String magnet(String hash, String name) {
        return "magnet:?xt=urn:btih:" + hash + "&dn=" + Uri.encode(name) + TRACKERS;
    }

    private static List<Hit> torrentsCsv(String q, String cat) throws Exception {
        String url = "https://torrents-csv.com/service/search?q=" + Uri.encode(q) + "&size=80";
        JSONObject root = new JSONObject(fetch(url));
        JSONArray arr = root.optJSONArray("torrents");
        List<Hit> out = new ArrayList<>();
        if (arr == null) return out;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String hash = o.optString("infohash");
            String name = o.optString("name");
            if (hash.isEmpty() || name.isEmpty()) continue;
            if (!keepTitle(name, cat)) continue;
            long created = o.optLong("created_unix", 0);
            out.add(new Hit(name, magnet(hash, name), "torrents-csv", "",
                    created > 0 ? String.valueOf(created) : "",
                    o.optLong("size_bytes", 0), o.optInt("seeders", 0), o.optInt("leechers", 0)));
        }
        return out;
    }

    private static List<Hit> archive(String q, String cat) throws Exception {
        String extra = archiveCategory(cat);
        String url = "https://archive.org/advancedsearch.php?q=" + Uri.encode(q) + extra
                + "&fl[]=identifier&fl[]=title&fl[]=item_size&fl[]=downloads&fl[]=publicdate"
                + "&rows=80&output=json";
        JSONObject root = new JSONObject(fetch(url));
        JSONArray docs = root.optJSONObject("response") == null
                ? null : root.getJSONObject("response").optJSONArray("docs");
        List<Hit> out = new ArrayList<>();
        if (docs == null) return out;
        for (int i = 0; i < docs.length(); i++) {
            JSONObject o = docs.optJSONObject(i);
            if (o == null) continue;
            String id = o.optString("identifier");
            String title = o.optString("title", id);
            if (id.isEmpty()) continue;
            String torrent = "https://archive.org/download/" + id + "/" + id + "_archive.torrent";
            out.add(new Hit(title, torrent, "Internet Archive",
                    "https://archive.org/details/" + id, o.optString("publicdate"),
                    o.optLong("item_size", 0), o.optInt("downloads", 0), 0));
        }
        return out;
    }

    private static List<Hit> pirateBay(String q, String cat) throws Exception {
        // apibay's &cat= filter often stalls; pull the query then keep matching TPB ids.
        String url = "https://apibay.org/q.php?q=" + Uri.encode(q);
        JSONArray arr = new JSONArray(fetch(url));
        List<Hit> out = new ArrayList<>();
        for (int i = 0; i < arr.length() && i < 80; i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String id = o.optString("id");
            String name = o.optString("name");
            String hash = o.optString("info_hash");
            if ("0".equals(id) || name.isEmpty() || hash.isEmpty()
                    || "No results returned".equalsIgnoreCase(name)) continue;
            if (!tpbKeep(o.optInt("category", parseInt(o.optString("category"))), name, cat)) continue;
            String page = "https://thepiratebay.org/description.php?id=" + id;
            out.add(new Hit(name, magnet(hash, name), "The Pirate Bay", page,
                    o.optString("added"), o.optLong("size", 0),
                    o.optInt("seeders", 0), o.optInt("leechers", 0)));
        }
        return out;
    }

    private static List<Hit> knaben(String q, String cat) throws Exception {
        JSONObject body = new JSONObject();
        body.put("query", q);
        body.put("size", 80);
        body.put("from", 0);
        body.put("orderBy", "seeders");
        JSONObject root = new JSONObject(fetchPost("https://api.knaben.org/v1", body.toString()));
        JSONArray arr = root.optJSONArray("hits");
        List<Hit> out = new ArrayList<>();
        if (arr == null) return out;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String title = o.optString("title");
            String knCat = o.optString("category");
            if (title.isEmpty() || !knabenKeep(knCat, title, cat)) continue;
            String mag = o.optString("magnetUrl");
            if (mag.isEmpty()) mag = o.optString("magnet");
            if (mag.isEmpty()) {
                String hash = o.optString("hash");
                if (!hash.isEmpty()) mag = magnet(hash, title);
            }
            if (mag.isEmpty()) continue;
            String src = o.optString("cachedOrigin", o.optString("tracker", "Knaben"));
            if (src.isEmpty()) src = "Knaben";
            out.add(new Hit(title, mag, src, o.optString("details"),
                    o.optString("date"), o.optLong("bytes", 0),
                    o.optInt("seeders", o.optInt("liveSeeders", 0)),
                    o.optInt("peers", o.optInt("livePeers", 0))));
        }
        return out;
    }

    private static List<Hit> yts(String q, String cat) throws Exception {
        if (!"all".equals(cat) && !"movies".equals(cat)) return Collections.emptyList();
        String qs = "query_term=" + Uri.encode(q) + "&limit=20&sort_by=seeds";
        JSONObject root = new JSONObject(fetchFirst(
                "https://yts.mx/api/v2/list_movies.json?" + qs,
                "https://yts.lt/api/v2/list_movies.json?" + qs,
                "https://yts.ag/api/v2/list_movies.json?" + qs));
        JSONObject data = root.optJSONObject("data");
        JSONArray movies = data == null ? null : data.optJSONArray("movies");
        List<Hit> out = new ArrayList<>();
        if (movies == null) return out;
        for (int i = 0; i < movies.length(); i++) {
            JSONObject m = movies.optJSONObject(i);
            if (m == null) continue;
            String title = m.optString("title_long", m.optString("title"));
            String page = m.optString("url");
            JSONArray torrents = m.optJSONArray("torrents");
            if (torrents == null) continue;
            for (int t = 0; t < torrents.length(); t++) {
                JSONObject o = torrents.optJSONObject(t);
                if (o == null) continue;
                String hash = o.optString("hash");
                if (hash.isEmpty() || title.isEmpty()) continue;
                String quality = o.optString("quality");
                String type = o.optString("type");
                String label = title + (quality.isEmpty() ? "" : " · " + quality)
                        + (type.isEmpty() ? "" : " " + type);
                out.add(new Hit(label, magnet(hash, label), "YTS", page,
                        o.optString("date_uploaded"), o.optLong("size_bytes", 0),
                        o.optInt("seeds", 0), o.optInt("peers", 0)));
            }
        }
        return out;
    }

    private static List<Hit> nyaa(String q, String cat) throws Exception {
        String c = nyaaCat(cat);
        String qs = "?page=rss&q=" + Uri.encode(q) + "&c=" + c + "&f=0";
        String xml = fetchFirst("https://nyaa.si/" + qs, "https://nyaa.iss.one/" + qs);
        if (xml == null || (xml.indexOf("<rss") < 0 && xml.indexOf("<item") < 0)) {
            throw new Exception("blocked");
        }
        List<Hit> out = new ArrayList<>();
        XmlPullParser p = Xml.newPullParser();
        p.setInput(new StringReader(xml));
        String title = "", link = "", hash = "", page = "", pub = "", sizeStr = "";
        int seeds = 0, leech = 0;
        boolean inItem = false;
        int event = p.getEventType();
        while (event != XmlPullParser.END_DOCUMENT) {
            String tag = p.getName();
            if (event == XmlPullParser.START_TAG) {
                String local = local(tag);
                if ("item".equals(local)) {
                    inItem = true;
                    title = link = hash = page = pub = sizeStr = "";
                    seeds = leech = 0;
                } else if (inItem) {
                    if ("title".equals(local)) title = p.nextText();
                    else if ("link".equals(local)) page = p.nextText();
                    else if ("guid".equals(local)) {
                        if (page.isEmpty()) page = p.nextText();
                        else p.nextText();
                    } else if ("pubDate".equals(local)) pub = p.nextText();
                    else if ("infoHash".equalsIgnoreCase(local)) hash = p.nextText();
                    else if ("seeders".equalsIgnoreCase(local)) seeds = parseInt(p.nextText());
                    else if ("leechers".equalsIgnoreCase(local)) leech = parseInt(p.nextText());
                    else if ("size".equalsIgnoreCase(local)) sizeStr = p.nextText();
                    else if ("enclosure".equals(local)) {
                        String enc = p.getAttributeValue(null, "url");
                        if (enc != null) link = enc;
                    }
                }
            } else if (event == XmlPullParser.END_TAG && inItem && "item".equals(local(tag))) {
                inItem = false;
                if (!title.isEmpty() && !hash.isEmpty()) {
                    out.add(new Hit(title, magnet(hash, title), "Nyaa", page, pub,
                            parseSize(sizeStr), seeds, leech));
                } else if (!title.isEmpty() && !link.isEmpty()) {
                    out.add(new Hit(title, link, "Nyaa", page, pub, parseSize(sizeStr), seeds, leech));
                }
            }
            event = p.next();
        }
        return out;
    }

    private static List<Hit> solidTorrents(String q, String cat) throws Exception {
        String solid = solidCat(cat);
        String qs = "q=" + Uri.encode(q) + "&category=" + Uri.encode(solid) + "&sort=seeders";
        JSONObject root = new JSONObject(fetchFirst(
                "https://solidtorrents.to/api/v1/search?" + qs,
                "https://solidtorrents.net/api/v1/search?" + qs));
        JSONArray arr = root.optJSONArray("results");
        if (arr == null) arr = root.optJSONArray("hits");
        List<Hit> out = new ArrayList<>();
        if (arr == null) return out;
        for (int i = 0; i < arr.length() && i < 80; i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String title = o.optString("title", o.optString("name"));
            if (title.isEmpty() || !keepTitle(title, cat)) continue;
            String mag = o.optString("magnet", o.optString("magneturi"));
            if (mag.isEmpty()) {
                String hash = o.optString("infohash", o.optString("ih"));
                if (!hash.isEmpty()) mag = magnet(hash, title);
            }
            if (mag.isEmpty()) continue;
            out.add(new Hit(title, mag, "Solid Torrents", o.optString("url"),
                    o.optString("imported", o.optString("date")),
                    o.optLong("size", 0), o.optInt("seeders", 0),
                    o.optInt("leechers", o.optInt("leeches", 0))));
        }
        return out;
    }

    private static List<Hit> jackett(String q, String cat, String base, String key) throws Exception {
        String root = base.endsWith("/") ? base.substring(0, base.length() - 1) : base;
        String url = root + "/api/v2.0/indexers/all/results?apikey=" + Uri.encode(key)
                + "&Query=" + Uri.encode(q);
        JSONObject json = new JSONObject(fetch(url));
        JSONArray arr = json.optJSONArray("Results");
        List<Hit> out = new ArrayList<>();
        if (arr == null) return out;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String magnet = o.optString("MagnetUri");
            if (magnet.isEmpty()) magnet = o.optString("Link");
            String title = o.optString("Title");
            if (magnet.isEmpty() || title.isEmpty()) continue;
            String trackerCat = o.optString("CategoryDesc", o.optString("Tracker"));
            if (!knabenKeep(trackerCat, title, cat) && !keepTitle(title, cat)) continue;
            int peers = o.optInt("Peers", 0);
            int seeds = o.optInt("Seeders", 0);
            out.add(new Hit(title, magnet, o.optString("Tracker", "Jackett"),
                    o.optString("Details"), o.optString("PublishDate"),
                    o.optLong("Size", 0), seeds, Math.max(0, peers - seeds)));
        }
        return out;
    }

    private static String archiveCategory(String cat) {
        switch (cat) {
            case "movies":
                return "%20AND%20mediatype%3Amovies";
            case "tv":
                return "%20AND%20(tv%20OR%20series%20OR%20episode%20OR%20television)";
            case "music":
                return "%20AND%20mediatype%3Aaudio";
            case "games":
                return "%20AND%20(game%20OR%20games%20OR%20rom%20OR%20collection%3Asoftwarelibrary)";
            case "anime":
                return "%20AND%20(anime)%20AND%20(mediatype%3Amovies%20OR%20subject%3Aanime)";
            case "software":
                return "%20AND%20mediatype%3Asoftware";
            case "books":
                return "%20AND%20mediatype%3Atexts";
            case "pictures":
                return "%20AND%20mediatype%3Aimage";
            default:
                return "";
        }
    }

    private static String nyaaCat(String cat) {
        switch (cat) {
            case "anime": return "1_0";
            case "music": return "2_0";
            case "books": return "3_0";
            case "movies":
            case "tv": return "4_0";
            case "pictures": return "5_0";
            case "software": return "6_1";
            case "games": return "6_2";
            default: return "0_0";
        }
    }

    private static String solidCat(String cat) {
        switch (cat) {
            case "movies":
            case "tv":
            case "anime": return "Video";
            case "music": return "Audio";
            case "games": return "Games";
            case "software": return "Application";
            case "books":
            case "pictures": return "Other";
            default: return "all";
        }
    }

    private static boolean tpbKeep(int tpbCat, String title, String want) {
        if ("all".equals(want)) return tpbCat < 500 || tpbCat >= 600;
        if (tpbCat >= 500 && tpbCat < 600) return false;
        switch (want) {
            case "movies":
                return tpbCat == 201 || tpbCat == 202 || tpbCat == 204
                        || tpbCat == 207 || tpbCat == 209 || tpbCat == 210 || tpbCat == 211
                        || (tpbCat >= 200 && tpbCat < 300 && !isTvTitle(title) && !isAnimeTitle(title));
            case "tv":
                return tpbCat == 205 || tpbCat == 208 || tpbCat == 212 || isTvTitle(title);
            case "music":
                return tpbCat >= 100 && tpbCat < 200;
            case "games":
                return tpbCat >= 400 && tpbCat < 500;
            case "software":
                return tpbCat >= 300 && tpbCat < 400;
            case "books":
                return tpbCat == 601 || tpbCat == 602;
            case "pictures":
                return tpbCat == 603 || tpbCat == 604;
            case "anime":
                return isAnimeTitle(title);
            default:
                return true;
        }
    }

    private static boolean knabenKeep(String knCat, String title, String want) {
        String c = knCat == null ? "" : knCat.toLowerCase(Locale.US);
        if (c.startsWith("xxx")) return false;
        if ("all".equals(want)) return true;
        switch (want) {
            case "movies":
                return c.startsWith("movies") && !c.contains("anime");
            case "tv":
                return c.startsWith("tv") && !c.contains("anime");
            case "music":
                return c.startsWith("audio") || c.contains("music") || c.contains("flac");
            case "games":
                return c.contains("game") || c.contains("roms");
            case "anime":
                return c.contains("anime") || isAnimeTitle(title);
            case "software":
                return (c.startsWith("pc") || c.contains("unix") || c.contains("mac")
                        || c.contains("android") || c.contains("ios")
                        || c.contains("application") || c.contains("software"))
                        && !c.contains("game");
            case "books":
                return c.startsWith("books") || c.contains("ebook") || c.contains("comic")
                        || c.contains("magazine") || c.contains("audiobook");
            case "pictures":
                return c.contains("image") || c.contains("picture") || c.contains("cover")
                        || c.contains("wallpaper") || isPictureTitle(title);
            default:
                return true;
        }
    }

    private static boolean keepTitle(String title, String want) {
        if ("all".equals(want) || title == null) return true;
        String t = title.toLowerCase(Locale.US);
        if (looksXxx(t)) return false;
        switch (want) {
            case "movies":
                if (isTvTitle(t) || isMusicTitle(t) || isBookTitle(t)) return false;
                if (isSoftwareTitle(t) && !hasVideoTag(t)) return false;
                return hasVideoTag(t) || !isWrongBucket(t, want);
            case "tv":
                return isTvTitle(t);
            case "music":
                return isMusicTitle(t);
            case "games":
                return isGameTitle(t);
            case "anime":
                return isAnimeTitle(t);
            case "software":
                return isSoftwareTitle(t) && !isGameTitle(t);
            case "books":
                return isBookTitle(t);
            case "pictures":
                return isPictureTitle(t);
            default:
                return true;
        }
    }

    private static boolean isWrongBucket(String t, String want) {
        if ("movies".equals(want)) {
            return isTvTitle(t) || isMusicTitle(t) || isBookTitle(t) || isGameTitle(t);
        }
        return false;
    }

    private static boolean isTvTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "s01", "s02", "s03", "s04", "s05", "s06", "s07", "s08", "s09",
                "season ", "season.", "complete series", "episode", "e01", "e02", "e03",
                "hdtv", "tvrip", "tv pack");
    }

    private static boolean isAnimeTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "anime", "ova", "ona", "fansub", "subsplease", "erai-raws",
                "horriblesubs", "dual audio", "bd 1080", "[subsplease]", "[erai]");
    }

    private static boolean isMusicTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "flac", "mp3", "320kbps", "v0", "discography", "album", "vinyl",
                "cd rip", "audiophile", "soundtrack", " ost", "web-dl audio");
    }

    private static boolean isGameTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "game", "gog ", "roms", " nsp", " xci", " cia",
                "fitgirl", "repack", "nintendo", "playstation", "xbox one", "xbox360",
                "switch ", "openttd", "supertux", "0 a.d", "wesnoth", "dosbox");
    }

    private static boolean isSoftwareTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "windows", "linux", "ubuntu", "debian", "fedora", "android",
                "macos", "osx", "apk", "x64", "x86", "setup", "installer", " lts",
                "server", "mint", "archlinux", "iso");
    }

    private static boolean isBookTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "epub", "pdf", "mobi", "azw", "ebook", "e-book", "gutenberg",
                "audiobook", "cbz", "cbr", "comic", "magazine", "novel");
    }

    private static boolean isPictureTitle(String title) {
        String t = title.toLowerCase(Locale.US);
        return hasAny(t, "jpg", "jpeg", "png", "wallpaper", "image set", "imageset",
                "photo", "picture", "poster", "artwork", "album art");
    }

    private static boolean hasVideoTag(String t) {
        return hasAny(t, "1080p", "720p", "2160p", "4k", "bluray", "blu-ray", "webrip",
                "web-dl", "webdl", "x264", "x265", "hevc", "remux", "dvdrip", "bdrip",
                "movie", "film", "camrip", "hdrip", "brrip");
    }

    private static boolean looksXxx(String t) {
        return hasAny(t, "xxx", "porn", "nsfw");
    }

    private static boolean hasAny(String hay, String... needles) {
        for (String n : needles) {
            if (hay.contains(n)) return true;
        }
        return false;
    }

    private static String normCat(String category) {
        if (category == null || category.trim().isEmpty()) return "all";
        return category.trim().toLowerCase(Locale.US);
    }

    private static String local(String tag) {
        if (tag == null) return "";
        int c = tag.indexOf(':');
        return c >= 0 ? tag.substring(c + 1) : tag;
    }

    private static int parseInt(String s) {
        try {
            return Integer.parseInt(s.trim());
        } catch (Exception e) {
            return 0;
        }
    }

    private static long parseSize(String s) {
        if (s == null || s.isEmpty()) return 0;
        Matcher m = SIZE_PAT.matcher(s.trim().replace(",", ""));
        if (!m.find()) {
            try {
                return Long.parseLong(s.trim());
            } catch (Exception e) {
                return 0;
            }
        }
        double n = Double.parseDouble(m.group(1));
        char u = Character.toUpperCase(m.group(2).charAt(0));
        if (u == 'K') return (long) (n * 1024);
        if (u == 'M') return (long) (n * 1024 * 1024);
        if (u == 'G') return (long) (n * 1024 * 1024 * 1024);
        if (u == 'T') return (long) (n * 1024L * 1024 * 1024 * 1024);
        return (long) n;
    }

    private static String fetch(String spec) throws Exception {
        return fetchTimed(spec, 8_000, 12_000);
    }

    private static String fetchFirst(String... specs) throws Exception {
        Exception last = null;
        for (String spec : specs) {
            try {
                return fetchTimed(spec, 5_000, 8_000);
            } catch (Exception e) {
                last = e;
            }
        }
        throw last != null ? last : new Exception("no url");
    }

    private static String fetchTimed(String spec, int connectMs, int readMs) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(spec).openConnection();
        c.setConnectTimeout(connectMs);
        c.setReadTimeout(readMs);
        c.setRequestProperty("User-Agent",
                "Mozilla/5.0 (Linux; Android 11) AppleWebKit/537.36 1nternetDownloader/1.0");
        c.setRequestProperty("Accept", "application/json, application/xml, text/xml, */*");
        c.setInstanceFollowRedirects(true);
        return readConn(c);
    }

    private static String fetchPost(String spec, String json) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(spec).openConnection();
        c.setConnectTimeout(8_000);
        c.setReadTimeout(12_000);
        c.setRequestMethod("POST");
        c.setDoOutput(true);
        c.setRequestProperty("User-Agent",
                "Mozilla/5.0 (Linux; Android 11) AppleWebKit/537.36 1nternetDownloader/1.0");
        c.setRequestProperty("Accept", "application/json");
        c.setRequestProperty("Content-Type", "application/json; charset=utf-8");
        byte[] body = json.getBytes(StandardCharsets.UTF_8);
        c.setFixedLengthStreamingMode(body.length);
        OutputStream os = c.getOutputStream();
        os.write(body);
        os.close();
        return readConn(c);
    }

    private static String readConn(HttpURLConnection c) throws Exception {
        int code = c.getResponseCode();
        InputStream in = code >= 400 ? c.getErrorStream() : c.getInputStream();
        if (in == null) throw new Exception("HTTP " + code);
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        byte[] tmp = new byte[8192];
        int n, total = 0;
        while ((n = in.read(tmp)) > 0) {
            total += n;
            if (total > 4_000_000) throw new Exception("response too large");
            buf.write(tmp, 0, n);
        }
        in.close();
        c.disconnect();
        if (code >= 400) throw new Exception("HTTP " + code);
        return new String(buf.toByteArray(), StandardCharsets.UTF_8);
    }

    static String bytes(long b) {
        if (b <= 0) return "—";
        return DownloadItem.formatBytes(b);
    }
}
