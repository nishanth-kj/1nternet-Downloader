package com.nishanth_kj.internetdownloader;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.ArrayList;
import java.util.List;

/**
 * Single-connection HTTP fetch with a chosen User-Agent. Used for YouTube
 * googlevideo URLs that 403 under the native curl agent.
 */
public final class DirectFetch {
    private static final int ID_BASE = 300000;
    private static final DirectFetch INSTANCE = new DirectFetch();

    public static DirectFetch get() {
        return INSTANCE;
    }

    public static boolean owns(int id) {
        return id > ID_BASE && id < 400000;
    }

    public static final class Snapshot {
        public int id;
        public String url;
        public String path;
        public String name;
        public long downloaded;
        public long total;
        public double speed;
        public int status;
    }

    private static final class Job {
        final Snapshot s = new Snapshot();
        volatile boolean stop;
        String ua;
        String referer;
        Thread thread;
    }

    private final List<Job> jobs = new ArrayList<>();
    private int nextId = ID_BASE + 1;

    public int add(String url, File dest, String ua, String name) {
        Job j = new Job();
        synchronized (this) {
            j.s.id = nextId++;
        }
        j.s.url = url;
        j.s.path = dest.getAbsolutePath();
        j.s.name = name == null || name.isEmpty() ? dest.getName() : name;
        j.s.status = 1;
        j.ua = ua == null || ua.isEmpty() ? "1nternetDownloader/1.0" : ua;
        if (url != null && url.contains("googlevideo.com")) {
            j.referer = "https://www.youtube.com/";
        }
        synchronized (jobs) {
            jobs.add(j);
        }
        j.thread = new Thread(() -> run(j), "direct-" + j.s.id);
        j.thread.start();
        return j.s.id;
    }

    public List<Snapshot> snapshots() {
        List<Snapshot> out = new ArrayList<>();
        synchronized (jobs) {
            for (Job j : jobs) out.add(j.s);
        }
        return out;
    }

    public void pause(int id) {
        synchronized (jobs) {
            for (Job j : jobs) {
                if (j.s.id == id && j.s.status == 1) {
                    j.stop = true;
                    j.s.status = 2;
                }
            }
        }
    }

    public void resume(int id) {
        Job found = null;
        synchronized (jobs) {
            for (Job j : jobs) {
                if (j.s.id == id && j.s.status == 2) {
                    j.stop = false;
                    j.s.status = 1;
                    j.s.downloaded = 0;
                    found = j;
                }
            }
        }
        if (found != null) {
            Job j = found;
            j.thread = new Thread(() -> run(j), "direct-" + j.s.id);
            j.thread.start();
        }
    }

    public void remove(int id, boolean deleteFile) {
        Job found = null;
        synchronized (jobs) {
            for (int i = 0; i < jobs.size(); i++) {
                if (jobs.get(i).s.id == id) {
                    found = jobs.remove(i);
                    break;
                }
            }
        }
        if (found == null) return;
        found.stop = true;
        if (deleteFile) {
            new File(found.s.path).delete();
            new File(found.s.path + ".part").delete();
        }
    }

    public void pauseAll() {
        synchronized (jobs) {
            for (Job j : jobs) {
                if (j.s.status == 1) {
                    j.stop = true;
                    j.s.status = 2;
                }
            }
        }
    }

    public void resumeAll() {
        List<Integer> ids = new ArrayList<>();
        synchronized (jobs) {
            for (Job j : jobs) if (j.s.status == 2) ids.add(j.s.id);
        }
        for (int id : ids) resume(id);
    }

    private void run(Job j) {
        File dest = new File(j.s.path);
        File part = new File(j.s.path + ".part");
        try {
            HttpURLConnection c = (HttpURLConnection) new URL(j.s.url).openConnection();
            c.setConnectTimeout(15_000);
            c.setReadTimeout(30_000);
            c.setInstanceFollowRedirects(true);
            c.setRequestProperty("User-Agent", j.ua);
            c.setRequestProperty("Accept", "*/*");
            if (j.referer != null && !j.referer.isEmpty()) {
                c.setRequestProperty("Referer", j.referer);
            }
            int code = c.getResponseCode();
            if (code >= 400) throw new Exception("HTTP " + code);
            long len = c.getContentLengthLong();
            if (len > 0) j.s.total = len;
            long t0 = System.nanoTime();
            try (InputStream in = c.getInputStream(); FileOutputStream out = new FileOutputStream(part)) {
                byte[] buf = new byte[64 * 1024];
                int n;
                while ((n = in.read(buf)) > 0) {
                    if (j.stop) {
                        j.s.status = 2;
                        c.disconnect();
                        return;
                    }
                    out.write(buf, 0, n);
                    j.s.downloaded += n;
                    double sec = (System.nanoTime() - t0) / 1_000_000_000.0;
                    if (sec > 0.15) j.s.speed = j.s.downloaded / sec;
                }
            }
            c.disconnect();
            if (dest.exists() && !dest.delete()) throw new Exception("replace failed");
            if (!part.renameTo(dest)) throw new Exception("save failed");
            if (j.s.total <= 0) j.s.total = j.s.downloaded;
            j.s.speed = 0;
            j.s.status = 3;
        } catch (Exception e) {
            android.util.Log.e("DirectFetch", "failed " + j.s.url, e);
            if (!j.stop) j.s.status = 4;
            part.delete();
        }
    }
}
