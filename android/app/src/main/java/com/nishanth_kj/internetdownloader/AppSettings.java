package com.nishanth_kj.internetdownloader;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;
import java.io.File;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The user's settings (Settings screen), stored in SharedPreferences. */
public final class AppSettings {
    private static final String FILE = "settings";

    public static final String CONNECTIONS = "connections";
    public static final String WIFI_ONLY = "wifi_only";
    public static final String CATCH_CLIPBOARD = "catch_clipboard";
    public static final String RENAME_DUPLICATES = "rename_duplicates";
    public static final String PROGRESS_NOTIFICATION = "progress_notification";
    public static final String NOTIFY_FINISHED = "notify_finished";
    public static final String NOTIFY_FAILED = "notify_failed";
    public static final String VIBRATE_FINISHED = "vibrate_finished";
    public static final String REMOVE_AFTER_DAYS = "remove_after_days";
    public static final String PAUSE_LOW_BATTERY = "pause_low_battery";
    public static final String T_DHT = "t_dht";
    public static final String T_LSD = "t_lsd";
    public static final String T_PORT_MAPPING = "t_port_mapping";
    public static final String T_RANDOM_PORT = "t_random_port";
    public static final String T_DOWN_KBPS = "t_down_kbps";
    public static final String T_UP_KBPS = "t_up_kbps";
    public static final String T_MAX_CONN = "t_max_conn";
    public static final String T_SEQUENTIAL = "t_sequential";
    public static final String T_KEEP_SEEDING = "t_keep_seeding";
    public static final String BLOCK_ADS = "block_ads";
    public static final String DESKTOP_SITE = "desktop_site";
    public static final String THEME = "theme";
    public static final String APP_LOCK = "app_lock";
    public static final String SPEED_KBPS = "speed_kbps";
    public static final String SCHED_ON = "sched_on";
    public static final String SCHED_START = "sched_start";
    public static final String SCHED_STOP = "sched_stop";
    public static final String MOVE_FINISHED = "move_finished";
    public static final String RSS_FEEDS = "rss_feeds";
    public static final String FLOATING = "floating";
    public static final String MAX_ACTIVE = "max_active";
    public static final String MIN_BATTERY = "min_battery";
    public static final String PROXY = "proxy";
    public static final String USER_AGENT = "user_agent";
    public static final String CONNECT_TIMEOUT = "connect_timeout";
    public static final String EXTRA_HEADERS = "extra_headers";
    public static final String WIFI_LOCK = "wifi_lock";
    public static final String AUTO_RESTART = "auto_restart_nonresumable";
    public static final String URL_LIMITS = "url_limits";
    public static final String CLIP_SKIP_TYPES = "clip_skip_types";
    public static final String AUTO_RETRY = "auto_retry";
    public static final String STORAGE_SD = "storage_sd";
    public static final String KEEP_AWAKE = "keep_awake";
    public static final String SEARCH_ENGINE = "search_engine";
    public static final String T_UTP = "t_utp";
    public static final String T_ENCRYPTION = "t_encryption";
    public static final String T_ANONYMOUS = "t_anonymous";
    public static final String BOOKMARKS = "bookmarks";
    public static final String HISTORY = "browser_history";
    public static final String JACKETT_URL = "jackett_url";
    public static final String JACKETT_KEY = "jackett_key";

    /** Search engines for the browser address bar: name, query prefix, home page. */
    public static final String[][] SEARCH_ENGINES = {
            {"DuckDuckGo", "https://duckduckgo.com/?q=", "https://duckduckgo.com"},
            {"Google", "https://www.google.com/search?q=", "https://www.google.com"},
            {"Bing", "https://www.bing.com/search?q=", "https://www.bing.com"},
            {"Startpage", "https://www.startpage.com/do/search?q=", "https://www.startpage.com"},
    };

    public static final int THEME_SYSTEM = 0;
    public static final int THEME_LIGHT = 1;
    public static final int THEME_DARK = 2;

    private final SharedPreferences prefs;

    public AppSettings(Context context) {
        prefs = context.getApplicationContext().getSharedPreferences(FILE, Context.MODE_PRIVATE);
    }

    /** Connections per download, 1–16. */
    public int connections() {
        return Math.max(1, Math.min(16, prefs.getInt(CONNECTIONS, 4)));
    }

    public boolean wifiOnly() {
        return prefs.getBoolean(WIFI_ONLY, false);
    }

    public boolean catchClipboard() {
        return prefs.getBoolean(CATCH_CLIPBOARD, true);
    }

    public boolean renameDuplicates() {
        return prefs.getBoolean(RENAME_DUPLICATES, true);
    }

    public boolean progressNotification() {
        return prefs.getBoolean(PROGRESS_NOTIFICATION, true);
    }

    public boolean notifyFailed() {
        return prefs.getBoolean(NOTIFY_FAILED, true);
    }

    public boolean vibrateFinished() {
        return prefs.getBoolean(VIBRATE_FINISHED, false);
    }

    public boolean notifyFinished() {
        return prefs.getBoolean(NOTIFY_FINISHED, true);
    }

    public boolean pauseOnLowBattery() {
        return prefs.getBoolean(PAUSE_LOW_BATTERY, true);
    }

    public boolean torrentDht() {
        return prefs.getBoolean(T_DHT, true);
    }

    public boolean torrentLsd() {
        return prefs.getBoolean(T_LSD, true);
    }

    public boolean torrentPortMapping() {
        return prefs.getBoolean(T_PORT_MAPPING, true);
    }

    public boolean torrentRandomPort() {
        return prefs.getBoolean(T_RANDOM_PORT, false);
    }

    /** KB/s, 0 = no limit. */
    public int torrentDownKbps() {
        return Math.max(0, prefs.getInt(T_DOWN_KBPS, 0));
    }

    public int torrentUpKbps() {
        return Math.max(0, prefs.getInt(T_UP_KBPS, 0));
    }

    public int torrentMaxConnections() {
        return Math.max(20, Math.min(1000, prefs.getInt(T_MAX_CONN, 200)));
    }

    public boolean torrentSequential() {
        return prefs.getBoolean(T_SEQUENTIAL, false);
    }

    public boolean torrentKeepSeeding() {
        return prefs.getBoolean(T_KEEP_SEEDING, true);
    }

    /** Built-in browser: block well-known ad and tracking domains. */
    public boolean blockAds() {
        return prefs.getBoolean(BLOCK_ADS, true);
    }

    /** Built-in browser: ask sites for their desktop version. */
    public boolean desktopSite() {
        return prefs.getBoolean(DESKTOP_SITE, false);
    }

    /** Remove finished downloads from the list after this many days (0 = never). */
    public int removeAfterDays() {
        return Math.max(0, prefs.getInt(REMOVE_AFTER_DAYS, 0));
    }

    /** THEME_SYSTEM, THEME_LIGHT or THEME_DARK. */
    public int theme() {
        int t = prefs.getInt(THEME, THEME_SYSTEM);
        return t >= THEME_SYSTEM && t <= THEME_DARK ? t : THEME_SYSTEM;
    }

    /** Ask for a fingerprint, face or the device PIN to open the app. */
    public boolean appLock() {
        return prefs.getBoolean(APP_LOCK, false);
    }

    /** Total speed for normal downloads, KB/s (0 = no limit). */
    public int speedLimitKbps() {
        return Math.max(0, prefs.getInt(SPEED_KBPS, 0));
    }

    public boolean schedulerOn() {
        return prefs.getBoolean(SCHED_ON, false);
    }

    /** "HH:MM" or empty. */
    public String scheduleStart() {
        return prefs.getString(SCHED_START, "02:00");
    }

    public String scheduleStop() {
        return prefs.getString(SCHED_STOP, "07:00");
    }

    /** "07:30" -> {7, 30}; null if empty or not a time. */
    public static int[] parseTime(String hhmm) {
        if (hhmm == null) return null;
        String[] p = hhmm.trim().split(":");
        if (p.length != 2) return null;
        try {
            int h = Integer.parseInt(p[0].trim()), m = Integer.parseInt(p[1].trim());
            return h >= 0 && h < 24 && m >= 0 && m < 60 ? new int[] {h, m} : null;
        } catch (NumberFormatException e) {
            return null;
        }
    }

    /** Move finished files to Download/1nternet Downloader (Android 10+). */
    public boolean moveFinished() {
        return prefs.getBoolean(MOVE_FINISHED, false);
    }

    /** [{"url": ..., "words": ...}] */
    public JSONArray rssFeeds() {
        try {
            return new JSONArray(prefs.getString(RSS_FEEDS, "[]"));
        } catch (JSONException e) {
            return new JSONArray();
        }
    }

    public boolean floatingWindow() {
        return prefs.getBoolean(FLOATING, false);
    }

    /** Downloads running at once; more wait their turn (0 = no limit). */
    public int maxActive() {
        return Math.max(0, prefs.getInt(MAX_ACTIVE, 3));
    }

    /** Don't start downloads on battery below this percentage (0 = no limit). */
    public int minBattery() {
        return Math.max(0, Math.min(100, prefs.getInt(MIN_BATTERY, 0)));
    }

    /** "http://host:port" or "socks5://host:port"; empty = no proxy. */
    public String proxy() {
        return prefs.getString(PROXY, "").trim();
    }

    public String userAgent() {
        return prefs.getString(USER_AGENT, "").trim();
    }

    public int connectTimeout() {
        return Math.max(3, Math.min(300, prefs.getInt(CONNECT_TIMEOUT, 15)));
    }

    /** Extra request headers, "Name: value" separated by | . */
    public String extraHeaders() {
        return prefs.getString(EXTRA_HEADERS, "").trim();
    }

    /** Per-download limits: {"url": [kbps, connections]}. */
    public JSONObject urlLimits() {
        try {
            return new JSONObject(prefs.getString(URL_LIMITS, "{}"));
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    public void setUrlLimit(String url, int kbps, int connections) {
        JSONObject all = urlLimits();
        try {
            if (kbps <= 0) all.remove(url);
            else all.put(url, new JSONArray().put(kbps).put(Math.max(1, connections)));
        } catch (Exception ignored) {
        }
        prefs.edit().putString(URL_LIMITS, all.toString()).apply();
    }

    /** Restart from 0 a failed download whose server doesn't support resuming. */
    public boolean autoRestartNonResumable() {
        return prefs.getBoolean(AUTO_RESTART, true);
    }

    public boolean wifiLock() {
        return prefs.getBoolean(WIFI_LOCK, true);
    }

    /** File types not offered when a link is copied, e.g. "html php". */
    public String clipSkipTypes() {
        return prefs.getString(CLIP_SKIP_TYPES, "html htm php asp aspx").trim();
    }

    public boolean autoRetry() {
        return prefs.getBoolean(AUTO_RETRY, true);
    }

    public boolean storageSd() {
        return prefs.getBoolean(STORAGE_SD, false);
    }

    public boolean keepAwake() {
        return prefs.getBoolean(KEEP_AWAKE, true);
    }

    public int searchEngine() {
        int i = prefs.getInt(SEARCH_ENGINE, 0);
        return i >= 0 && i < SEARCH_ENGINES.length ? i : 0;
    }

    public boolean torrentUtp() {
        return prefs.getBoolean(T_UTP, true);
    }

    /** 0 = prefer encryption, 1 = require it, 2 = off. */
    public int torrentEncryption() {
        int i = prefs.getInt(T_ENCRYPTION, 0);
        return i >= 0 && i <= 2 ? i : 0;
    }

    public boolean torrentAnonymous() {
        return prefs.getBoolean(T_ANONYMOUS, false);
    }

    /** Optional Jackett base URL for torrent search, e.g. http://127.0.0.1:9117 */
    public String jackettUrl() {
        String u = prefs.getString(JACKETT_URL, "");
        return u == null ? "" : u.trim();
    }

    public String jackettKey() {
        String k = prefs.getString(JACKETT_KEY, "");
        return k == null ? "" : k.trim();
    }

    /** [{"title": ..., "url": ...}] */
    public JSONArray bookmarks() {
        try {
            return new JSONArray(prefs.getString(BOOKMARKS, "[]"));
        } catch (JSONException e) {
            return new JSONArray();
        }
    }

    /** Homepage for the built-in browser (selected search engine). */
    public String browserHome() {
        return SEARCH_ENGINES[searchEngine()][2];
    }

    /** Search URL for a typed query in the address bar. */
    public String searchUrl(String query) {
        return SEARCH_ENGINES[searchEngine()][1] + android.net.Uri.encode(query);
    }

    /** Recent browser pages, newest first: [{"title": ..., "url": ...}]. */
    public JSONArray history() {
        try {
            return new JSONArray(prefs.getString(HISTORY, "[]"));
        } catch (JSONException e) {
            return new JSONArray();
        }
    }

    public void addHistory(String title, String url) {
        if (url == null || !url.startsWith("http")) return;
        try {
            JSONArray all = history();
            JSONArray next = new JSONArray();
            next.put(new JSONObject()
                    .put("title", title == null || title.isEmpty() ? url : title)
                    .put("url", url));
            for (int i = 0; i < all.length() && next.length() < 100; i++) {
                JSONObject row = all.optJSONObject(i);
                if (row == null) continue;
                if (url.equals(row.optString("url"))) continue;
                next.put(row);
            }
            prefs.edit().putString(HISTORY, next.toString()).apply();
        } catch (JSONException ignored) {
            // keep previous history
        }
    }

    /** The memory card's app folder when one is present. */
    public static File sdCardDir(Context context) {
        File[] dirs = context.getExternalFilesDirs(null);
        return dirs.length > 1 && dirs[1] != null ? dirs[1] : null;
    }

    /** Where new downloads are saved: the phone, or the memory card (Settings › Storage). */
    public static File downloadDir(Context context) {
        if (new AppSettings(context).storageSd()) {
            File sd = sdCardDir(context);
            if (sd != null) return sd;
        }
        return context.getExternalFilesDir(null);
    }

    public SharedPreferences raw() {
        return prefs;
    }

    /** True when the active network is metered or not Wi-Fi/Ethernet. */
    public static boolean onMobileData(Context context) {
        ConnectivityManager cm = context.getSystemService(ConnectivityManager.class);
        if (cm == null) return false;
        NetworkCapabilities caps = cm.getNetworkCapabilities(cm.getActiveNetwork());
        if (caps == null) return false;
        boolean unmeteredLocal = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
                || caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET);
        return !unmeteredLocal;
    }
}
