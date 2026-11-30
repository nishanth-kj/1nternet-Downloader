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
        dropJobs(id, null, deleteFile);
    }

    /** Drops every job for this address (id can be wrong after a mis-route). */
    public void removeUrl(String url, boolean deleteFile) {
        dropJobs(-1, url, deleteFile);
    }

    private void dropJobs(int id, String url, boolean deleteFile) {
        List<Job> found = new ArrayList<>();
        synchronized (jobs) {
            for (int i = jobs.size() - 1; i >= 0; i--) {
                Job j = jobs.get(i);
                boolean match = (id >= 0 && j.s.id == id)
                        || (url != null && !url.isEmpty() && url.equals(j.s.url));
                if (match) found.add(jobs.remove(i));
            }
        }
        for (Job j : found) {
            j.stop = true;
            if (deleteFile && j.s.path != null) {
                //noinspection ResultOfMethodCallIgnored
                new File(j.s.path).delete();
                //noinspection ResultOfMethodCallIgnored
                new File(j.s.path + ".part").delete();
            }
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
            long existing = part.exists() ? part.length() : 0;
            if (existing > 0) j.s.downloaded = existing;

            HttpURLConnection c = (HttpURLConnection) new URL(j.s.url).openConnection();
            c.setConnectTimeout(15_000);
            c.setReadTimeout(30_000);
            c.setInstanceFollowRedirects(true);
            c.setRequestProperty("User-Agent", j.ua);
            c.setRequestProperty("Accept", "*/*");
            if (j.referer != null && !j.referer.isEmpty()) {
                c.setRequestProperty("Referer", j.referer);
            }
            if (existing > 0) {
                c.setRequestProperty("Range", "bytes=" + existing + "-");
            }
            int code = c.getResponseCode();
            if (code >= 400) throw new Exception("HTTP " + code);

            boolean append = false;
            if (existing > 0) {
                if (code == HttpURLConnection.HTTP_PARTIAL) {
                    String range = c.getHeaderField("Content-Range");
                    if (range == null || !range.startsWith("bytes " + existing + "-")) {
                        throw new Exception("bad Content-Range " + range);
                    }
                    Long total = parseRangeTotal(range);
                    if (j.s.total > 0 && total != null && total != j.s.total) {
                        throw new Exception("Content-Range total " + total + " != " + j.s.total);
                    }
                    if (total != null) j.s.total = total;
                    append = true;
                } else if (code == HttpURLConnection.HTTP_OK) {
                    existing = 0;
                    j.s.downloaded = 0;
                } else {
                    throw new Exception("HTTP " + code);
                }
            }
            long len = c.getContentLengthLong();
            if (!append && len > 0) j.s.total = len;
            else if (append && j.s.total <= 0 && len > 0) j.s.total = existing + len;

            long t0 = System.nanoTime();
            long startedAt = j.s.downloaded;
            try (InputStream in = c.getInputStream(); FileOutputStream out = new FileOutputStream(part, append)) {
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
                    if (sec > 0.15) j.s.speed = (j.s.downloaded - startedAt) / sec;
                }
            }
            c.disconnect();
            if (j.stop) {
                j.s.status = 2;
                return;
            }
            if (j.s.total > 0 && part.length() != j.s.total) {
                throw new Exception("truncated: " + part.length() + " of " + j.s.total);
            }
            if (dest.exists() && !dest.delete()) throw new Exception("replace failed");
            if (!part.renameTo(dest)) throw new Exception("save failed");
            if (j.s.total <= 0) j.s.total = j.s.downloaded;
            j.s.speed = 0;
            j.s.status = 3;
        } catch (Exception e) {
            android.util.Log.e("DirectFetch", "failed " + j.s.url, e);
            if (!j.stop) j.s.status = 4;
            if (j.s.downloaded <= 0) part.delete();
        }
    }

    /** `bytes 100-199/1000` → 1000. Unspecified totals (`*`) return null. */
    static Long parseRangeTotal(String header) {
        if (header == null) return null;
        int slash = header.lastIndexOf('/');
        if (slash < 0 || slash + 1 >= header.length()) return null;
        String total = header.substring(slash + 1).trim();
        if (total.isEmpty() || "*".equals(total)) return null;
        try {
            long n = Long.parseLong(total);
            return n >= 0 ? n : null;
        } catch (NumberFormatException e) {
            return null;
        }
    }
}
