package com.nishanth_kj.internetdownloader;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;

/** The user's settings (Settings screen), stored in SharedPreferences. */
public final class AppSettings {
    private static final String FILE = "settings";

    public static final String CONNECTIONS = "connections";
    public static final String WIFI_ONLY = "wifi_only";
    public static final String CATCH_CLIPBOARD = "catch_clipboard";
    public static final String RENAME_DUPLICATES = "rename_duplicates";
    public static final String PROGRESS_NOTIFICATION = "progress_notification";
    public static final String NOTIFY_FINISHED = "notify_finished";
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
    public org.json.JSONArray rssFeeds() {
        try {
            return new org.json.JSONArray(prefs.getString(RSS_FEEDS, "[]"));
        } catch (org.json.JSONException e) {
            return new org.json.JSONArray();
        }
    }

    public boolean floatingWindow() {
        return prefs.getBoolean(FLOATING, false);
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
