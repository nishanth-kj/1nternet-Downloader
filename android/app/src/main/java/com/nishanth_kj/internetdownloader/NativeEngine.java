package com.nishanth_kj.internetdownloader;

/**
 * Static access to the native HTTP engine, so the download service can read progress
 * and pause/resume without an activity. The engine itself is a process-wide singleton.
 */
public final class NativeEngine {
    static {
        System.loadLibrary("internetdownloader");
    }

    private NativeEngine() {}

    /** JSON array of every download (same shape the list uses). */
    public static native String getAllDownloads();

    public static native void pauseAll();

    public static native void resumeAll();

    public static native void pause(int id);

    public static native void resume(int id);

    /** Starts an HTTP download without an activity (RSS feeds). Returns its id. */
    public static native int startDownload(String url, String destination, int threads);

    /** Total download speed for all normal downloads, bytes per second (0 = no limit). */
    public static native void setSpeedLimit(long bytesPerSecond);

    /** Proxy ("" = none), user agent ("" = default), connect timeout (s) and "Name: value" header lines. */
    public static native void setNetworkOptions(String proxy, String userAgent, int connectTimeoutSeconds, String headers);

    /** Starts a download over from the beginning. */
    public static native void restart(int id);

    /** Speed limit for one link, bytes/s per connection (0 = none); applies to new connections. */
    public static native void setUrlSpeedLimit(String url, long bytesPerConnection);

    /** What the browser sent with a link (the page it was on, and cookies), used for that link's requests. */
    public static native void setRequestHeaders(String url, String referer, String cookies);
}
