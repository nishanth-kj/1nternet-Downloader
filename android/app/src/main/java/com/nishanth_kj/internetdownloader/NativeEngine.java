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

    /** Total download speed for all normal downloads, bytes per second (0 = no limit). */
    public static native void setSpeedLimit(long bytesPerSecond);
}
