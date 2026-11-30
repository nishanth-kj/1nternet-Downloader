package com.nishanth_kj.internetdownloader;

import android.net.Uri;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/**
 * Helpers for the built-in browser: which requests are ads/trackers (blocked when the
 * setting is on) and which are media files worth offering for download.
 */
public final class BrowserGuard {
    private BrowserGuard() {}

    /** Well-known ad and tracking domains (subdomains match too). A short, safe list. */
    private static final Set<String> AD_DOMAINS = new HashSet<>(Arrays.asList(
            "doubleclick.net", "googlesyndication.com", "googleadservices.com", "google-analytics.com",
            "googletagmanager.com", "googletagservices.com", "adservice.google.com", "pagead2.googlesyndication.com",
            "adnxs.com", "adsrvr.org", "advertising.com", "amazon-adsystem.com", "taboola.com", "outbrain.com",
            "criteo.com", "criteo.net", "pubmatic.com", "rubiconproject.com", "openx.net", "casalemedia.com",
            "scorecardresearch.com", "quantserve.com", "moatads.com", "adform.net", "smartadserver.com",
            "popads.net", "popcash.net", "propellerads.com", "exoclick.com", "juicyads.com", "trafficjunky.net",
            "adsterra.com", "hotjar.com", "mixpanel.com", "zedo.com", "yieldmo.com", "bidswitch.net",
            "33across.com", "media.net", "revcontent.com", "mgid.com", "adcolony.com", "unityads.unity3d.com",
            "app-measurement.com", "facebook.net"));

    private static final String[] MEDIA_EXTENSIONS = {
            ".mp4", ".m4v", ".mkv", ".webm", ".mov", ".avi", ".flv", ".3gp",
            ".mp3", ".m4a", ".aac", ".ogg", ".opus", ".flac", ".wav",
            ".m3u8", ".mpd",
            ".jpg", ".jpeg", ".png", ".gif", ".webp"
    };

    /** True for requests to a listed ad/tracking domain or one of its subdomains. */
    public static boolean isAd(Uri uri) {
        String host = uri.getHost();
        if (host == null) return false;
        host = host.toLowerCase(Locale.US);
        while (true) {
            if (AD_DOMAINS.contains(host)) return true;
            int dot = host.indexOf('.');
            if (dot < 0 || host.indexOf('.', dot + 1) < 0) return false;
            host = host.substring(dot + 1);
        }
    }

    /** Media file the page loaded (by extension or Accept/type hint), or null. */
    public static String mediaKind(Uri uri, String acceptOrType) {
        String path = uri.getPath() == null ? "" : uri.getPath().toLowerCase(Locale.US);
        for (String ext : MEDIA_EXTENSIONS) {
            if (path.endsWith(ext)) {
                if (ext.equals(".m3u8") || ext.equals(".mpd")) return "stream";
                if (isAudio(ext)) return "audio";
                if (isImage(ext)) return "image";
                return "video";
            }
        }
        if (acceptOrType != null) {
            String t = acceptOrType.toLowerCase(Locale.US);
            if (t.startsWith("video/")) return "video";
            if (t.startsWith("audio/")) return "audio";
            if (t.startsWith("image/")) return "image";
        }
        return null;
    }

    private static boolean isAudio(String ext) {
        return ext.equals(".mp3") || ext.equals(".m4a") || ext.equals(".aac") || ext.equals(".ogg")
                || ext.equals(".opus") || ext.equals(".flac") || ext.equals(".wav");
    }

    private static boolean isImage(String ext) {
        return ext.equals(".jpg") || ext.equals(".jpeg") || ext.equals(".png")
                || ext.equals(".gif") || ext.equals(".webp");
    }

    /** Desktop Chrome user agent for "Desktop site". */
    public static final String DESKTOP_UA =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
}
