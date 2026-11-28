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
    public static final String BLOCK_ADS = "block_ads";
    public static final String DESKTOP_SITE = "desktop_site";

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
