package com.nishanth_kj.internetdownloader;

import android.media.MediaCodec;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.concurrent.Executors;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Arrays;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.crypto.Cipher;
import javax.crypto.spec.IvParameterSpec;
import javax.crypto.spec.SecretKeySpec;

/**
 * Downloads HLS video streams (.m3u8): best variant, segments fetched in parallel and
 * written in order into one .ts file. Encrypted streams are refused. Resume starts over.
 */
public final class HlsEngine {
    private static final String TAG = "IDR_Hls";
    private static final int ID_BASE = 200000;
    private static final int PARALLEL = 4;
    private static final String UA = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36";
    private static final HlsEngine INSTANCE = new HlsEngine();

    public static HlsEngine get() {
        return INSTANCE;
    }

    /** True for links to an HLS playlist. */
    public static boolean isHls(String url) {
        if (url == null) return false;
        String path = url.toLowerCase(Locale.US);
        int q = path.indexOf('?');
        if (q >= 0) path = path.substring(0, q);
        return path.startsWith("http") && path.endsWith(".m3u8");
    }

    /** HLS playlists and DASH manifests. */
    public static boolean isStream(String url) {
        return isHls(url) || DashManifest.isDash(url);
    }

    /** HLS/DASH ids are 200001–299999. DirectFetch starts at 300000. */
    public static boolean owns(int id) {
        return id > ID_BASE && id < 300000;
    }

    public static final class Snapshot {
        public int id;
        public String url;
        public String path;
        public String name;
        public long downloaded;
        public long total;
        public double speed;
        public int status; // 0 queued, 1 downloading, 2 paused, 3 completed, 4 error
        public String error;
    }

    private static final class Job {
        final Snapshot s = new Snapshot();
        volatile boolean stop;
        Thread thread;
        /** Per segment (same order as the URLs): {keyUrl, ivHex or null, sequence} or null. */
        List<String[]> keys;
        long speedMark;
        long speedAt;
    }

    private final Map<Integer, Job> jobs = new LinkedHashMap<>();
    private int nextId = ID_BASE;

    private HlsEngine() {}

    public synchronized int add(String url, File dest) {
        Job job = new Job();
        job.s.id = ++nextId;
        job.s.url = url;
        job.s.path = dest.getAbsolutePath();
        job.s.name = dest.getName();
        jobs.put(job.s.id, job);
        start(job);
        return job.s.id;
    }

    private void start(Job job) {
        job.stop = false;
        job.s.status = 1;
        job.s.error = null;
        job.s.downloaded = 0;
        job.thread = new Thread(() -> run(job), "hls-" + job.s.id);
        job.thread.start();
    }

    public synchronized void pause(int id) {
        Job j = jobs.get(id);
        if (j != null && j.s.status == 1) {
            j.stop = true;
            j.s.status = 2;
        }
    }

    public synchronized void resume(int id) {
        Job j = jobs.get(id);
        if (j != null && (j.s.status == 2 || j.s.status == 4)) start(j);
    }

    public synchronized void pauseAll() {
        for (Job j : jobs.values()) {
            if (j.s.status == 1) {
                j.stop = true;
                j.s.status = 2;
            }
        }
    }

    public synchronized void resumeAll() {
        List<Integer> ids = new ArrayList<>();
        for (Job j : jobs.values()) {
            if (j.s.status == 2) ids.add(j.s.id);
        }
        for (int id : ids) resume(id);
    }

    public synchronized void remove(int id, boolean deleteFile) {
        Job j = jobs.remove(id);
        if (j == null) return;
        j.stop = true;
        if (deleteFile && j.s.path != null) {
            //noinspection ResultOfMethodCallIgnored
            new File(j.s.path).delete();
            //noinspection ResultOfMethodCallIgnored
            new File(j.s.path + ".part").delete();
        }
    }

    /** Drops every job for this address (id can be wrong after a mis-route). */
    public synchronized void removeUrl(String url, boolean deleteFile) {
        if (url == null || url.isEmpty()) return;
        List<Integer> ids = new ArrayList<>();
        for (Job j : jobs.values()) {
            if (url.equals(j.s.url)) ids.add(j.s.id);
        }
        for (int id : ids) remove(id, deleteFile);
    }

    public synchronized List<Snapshot> snapshots() {
        List<Snapshot> out = new ArrayList<>();
        long now = System.currentTimeMillis();
        for (Job j : jobs.values()) {
            if (j.s.status == 1 && now - j.speedAt >= 1000) {
                long d = j.s.downloaded;
                j.s.speed = j.speedAt == 0 ? 0 : (d - j.speedMark) * 1000.0 / (now - j.speedAt);
                j.speedMark = d;
                j.speedAt = now;
            } else if (j.s.status != 1) {
                j.s.speed = 0;
            }
            out.add(j.s);
        }
        return out;
    }

    // ---- download ------------------------------------------------------------------

    private void run(Job job) {
        if (DashManifest.isDash(job.s.url)) {
            runDash(job);
            return;
        }
        File out = new File(job.s.path);
        File temp = new File(job.s.path + ".part");
        try {
            String playlistUrl = job.s.url;
            String text = new String(fetch(playlistUrl), "UTF-8");
            String variant = bestVariant(playlistUrl, text);
            if (variant != null) {
                playlistUrl = variant;
                text = new String(fetch(playlistUrl), "UTF-8");
            }
            List<String> urls = mediaSegments(playlistUrl, text);
            job.keys = segmentKeys(playlistUrl, text);
            if (!writeSegments(job, urls, temp, 0, urls.size())) return;
            //noinspection ResultOfMethodCallIgnored
            out.delete();
            if (!temp.renameTo(out)) throw new Exception("couldn't save " + out.getName());
            job.s.total = job.s.downloaded;
            job.s.status = 3;
        } catch (Exception e) {
            if (job.stop) return;
            Log.e(TAG, "Stream download failed", e);
            job.s.error = e.getMessage();
            job.s.status = 4;
            //noinspection ResultOfMethodCallIgnored
            temp.delete();
        }
    }

    /**
     * Fetches segments in parallel and writes them in order to `file`. `doneBefore` and
     * `totalCount` let two tracks share one progress estimate. False when paused.
     */
    private boolean writeSegments(Job job, List<String> urls, File file, int doneBefore, int totalCount) throws Exception {
        ExecutorService pool = Executors.newFixedThreadPool(PARALLEL);
        try (OutputStream os = new FileOutputStream(file)) {
            List<Future<byte[]>> pending = new ArrayList<>();
            int next = 0;
            for (int done = 0; done < urls.size(); done++) {
                while (next < urls.size() && pending.size() - done < PARALLEL) {
                    final String u = urls.get(next++);
                    pending.add(pool.submit(() -> fetchWithRetry(u)));
                }
                if (job.stop) return false;
                byte[] data = pending.get(done).get();
                if (job.keys != null && done < job.keys.size() && job.keys.get(done) != null) {
                    data = decrypt(data, job.keys.get(done));
                }
                os.write(data);
                job.s.downloaded += data.length;
                int count = doneBefore + done + 1;
                job.s.total = job.s.downloaded / count * Math.max(totalCount, count);
            }
        } finally {
            pool.shutdownNow();
        }
        return !job.stop;
    }

    /**
     * DASH: best video and audio track, each joined into one file, then put together into
     * one .mp4 with MediaMuxer. If that fails the two files are kept (.video.mp4 / .audio.m4a).
     */
    private void runDash(Job job) {
        File out = new File(job.s.path);
        File videoPart = new File(job.s.path + ".video.part");
        File audioPart = new File(job.s.path + ".audio.part");
        try {
            DashManifest plan = DashManifest.parse(job.s.url, new String(fetch(job.s.url), "UTF-8"));
            int total = plan.video.size() + plan.audio.size();
            if (!plan.video.isEmpty() && !writeSegments(job, plan.video, videoPart, 0, total)) return;
            if (!plan.audio.isEmpty() && !writeSegments(job, plan.audio, audioPart, plan.video.size(), total)) return;
            //noinspection ResultOfMethodCallIgnored
            out.delete();
            if (plan.video.isEmpty() || plan.audio.isEmpty()) {
                File only = plan.video.isEmpty() ? audioPart : videoPart;
                if (!only.renameTo(out)) throw new Exception("couldn't save " + out.getName());
            } else if (mux(videoPart, audioPart, out)) {
                //noinspection ResultOfMethodCallIgnored
                videoPart.delete();
                //noinspection ResultOfMethodCallIgnored
                audioPart.delete();
            } else {
                String stem = out.getName().replaceFirst("\\.[^.]+$", "");
                File v = new File(out.getParentFile(), stem + ".video.mp4");
                File a = new File(out.getParentFile(), stem + ".audio.m4a");
                if (!videoPart.renameTo(v) || !audioPart.renameTo(a)) throw new Exception("couldn't save the video and audio files");
                job.s.path = v.getAbsolutePath();
                job.s.name = v.getName();
            }
            job.s.total = job.s.downloaded;
            job.s.status = 3;
        } catch (Exception e) {
            if (job.stop) return;
            Log.e(TAG, "DASH download failed", e);
            job.s.error = e.getMessage();
            job.s.status = 4;
            //noinspection ResultOfMethodCallIgnored
            videoPart.delete();
            //noinspection ResultOfMethodCallIgnored
            audioPart.delete();
        }
    }

    /** Copies the video track of one file and the audio track of another into one MP4. */
    static boolean mux(File video, File audio, File out) {
        MediaExtractor v = new MediaExtractor();
        MediaExtractor a = new MediaExtractor();
        MediaMuxer muxer = null;
        boolean started = false;
        try {
            v.setDataSource(video.getAbsolutePath());
            a.setDataSource(audio.getAbsolutePath());
            int vt = track(v, "video/");
            int at = track(a, "audio/");
            if (vt < 0 || at < 0) return false;
            v.selectTrack(vt);
            a.selectTrack(at);
            muxer = new MediaMuxer(out.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            int mv = muxer.addTrack(v.getTrackFormat(vt));
            int ma = muxer.addTrack(a.getTrackFormat(at));
            muxer.start();
            started = true;
            copySamples(v, muxer, mv);
            copySamples(a, muxer, ma);
            return true;
        } catch (Exception e) {
            Log.w(TAG, "Joining video and audio failed", e);
            return false;
        } finally {
            try {
                if (muxer != null) {
                    if (started) muxer.stop();
                    muxer.release();
                }
            } catch (Exception ignored) {
                // a failed mux leaves a broken file; the caller keeps the parts
            }
            v.release();
            a.release();
        }
    }

    private static int track(MediaExtractor ex, String prefix) {
        for (int i = 0; i < ex.getTrackCount(); i++) {
            String mime = ex.getTrackFormat(i).getString(MediaFormat.KEY_MIME);
            if (mime != null && mime.startsWith(prefix)) return i;
        }
        return -1;
    }

    private static void copySamples(MediaExtractor ex, MediaMuxer muxer, int track) {
        ByteBuffer buf = ByteBuffer.allocate(4 * 1024 * 1024);
        MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
        int size;
        while ((size = ex.readSampleData(buf, 0)) >= 0) {
            info.offset = 0;
            info.size = size;
            info.presentationTimeUs = ex.getSampleTime();
            info.flags = (ex.getSampleFlags() & MediaExtractor.SAMPLE_FLAG_SYNC) != 0
                    ? MediaCodec.BUFFER_FLAG_KEY_FRAME : 0;
            muxer.writeSampleData(track, buf, info);
            ex.advance();
        }
    }

    private static byte[] fetchWithRetry(String url) throws Exception {
        Exception last = null;
        for (int i = 0; i < 3; i++) {
            try {
                return fetch(url);
            } catch (Exception e) {
                last = e;
                Thread.sleep(500L * (i + 1));
            }
        }
        throw last;
    }

    private static byte[] fetch(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setRequestProperty("User-Agent", UA);
        c.setConnectTimeout(15000);
        c.setReadTimeout(30000);
        int code = c.getResponseCode();
        if (code < 200 || code >= 300) throw new Exception("HTTP " + code + " for " + url);
        try (InputStream in = c.getInputStream(); ByteArrayOutputStream buf = new ByteArrayOutputStream()) {
            byte[] b = new byte[64 * 1024];
            int n;
            while ((n = in.read(b)) > 0) buf.write(b, 0, n);
            return buf.toByteArray();
        } finally {
            c.disconnect();
        }
    }

    /** AES-128 keys of a media playlist, one entry per URL from mediaSegments (init first). */
    static List<String[]> segmentKeys(String base, String text) throws Exception {
        List<String[]> out = new ArrayList<>();
        String keyUrl = null, iv = null;
        long seq = 0;
        boolean hasInit = false;
        Pattern uri = Pattern.compile("URI=\"([^\"]+)\"");
        Pattern ivp = Pattern.compile("IV=0[xX]([0-9a-fA-F]+)");
        for (String raw : text.split("\n")) {
            String line = raw.trim();
            if (line.startsWith("#EXT-X-MEDIA-SEQUENCE:")) {
                seq = Long.parseLong(line.substring(22).trim());
            } else if (line.startsWith("#EXT-X-KEY:")) {
                if (line.contains("METHOD=NONE")) {
                    keyUrl = null;
                } else {
                    Matcher m = uri.matcher(line);
                    keyUrl = m.find() ? new URL(new URL(base), m.group(1)).toString() : null;
                    Matcher v = ivp.matcher(line);
                    iv = v.find() ? v.group(1) : null;
                }
            } else if (line.startsWith("#EXT-X-MAP:")) {
                hasInit = true;
            } else if (!line.isEmpty() && !line.startsWith("#")) {
                out.add(keyUrl == null ? null : new String[] {keyUrl, iv, Long.toString(seq)});
                seq++;
            }
        }
        if (hasInit) out.add(0, null); // the init section isn't encrypted here
        return out;
    }

    private final Map<String, byte[]> keyCache = new HashMap<>();

    private byte[] decrypt(byte[] data, String[] key) throws Exception {
        byte[] k;
        synchronized (keyCache) {
            k = keyCache.get(key[0]);
            if (k == null) {
                k = fetch(key[0]);
                keyCache.put(key[0], k);
            }
        }
        byte[] iv = new byte[16];
        if (key[1] != null) {
            String hex = key[1].length() > 32 ? key[1].substring(key[1].length() - 32) : key[1];
            hex = String.format(Locale.US, "%32s", hex).replace(' ', '0');
            for (int i = 0; i < 16; i++) iv[i] = (byte) Integer.parseInt(hex.substring(i * 2, i * 2 + 2), 16);
        } else {
            long seq = Long.parseLong(key[2]);
            for (int i = 15; i >= 8; i--) {
                iv[i] = (byte) (seq & 0xff);
                seq >>= 8;
            }
        }
        if (data.length == 0 || data.length % 16 != 0) throw new Exception("encrypted segment has a bad length");
        Cipher c = Cipher.getInstance("AES/CBC/NoPadding");
        c.init(Cipher.DECRYPT_MODE, new SecretKeySpec(k, "AES"), new IvParameterSpec(iv));
        byte[] plain = c.doFinal(data);
        // HLS (RFC 8216) pads with PKCS#7; strip it, keeping the data if the padding looks wrong.
        int pad = plain[plain.length - 1] & 0xff;
        if (pad < 1 || pad > 16) return plain;
        for (int i = plain.length - pad; i < plain.length; i++) {
            if ((plain[i] & 0xff) != pad) return plain;
        }
        return Arrays.copyOf(plain, plain.length - pad);
    }

    /** Highest-bandwidth variant of a master playlist, or null for a media playlist. */
    static String bestVariant(String base, String text) throws Exception {
        Pattern bw = Pattern.compile("BANDWIDTH=(\\d+)");
        long best = -1;
        String pick = null;
        Long pending = null;
        for (String raw : text.split("\n")) {
            String line = raw.trim();
            if (line.startsWith("#EXT-X-STREAM-INF:")) {
                Matcher m = bw.matcher(line);
                pending = m.find() ? Long.parseLong(m.group(1)) : 0L;
            } else if (!line.isEmpty() && !line.startsWith("#") && pending != null) {
                if (pending > best) {
                    best = pending;
                    pick = new URL(new URL(base), line).toString();
                }
                pending = null;
            }
        }
        return pick;
    }

    /** Init section (if any) followed by the segments, as absolute URLs. */
    static List<String> mediaSegments(String base, String text) throws Exception {
        if (!text.trim().startsWith("#EXTM3U")) throw new Exception("not a stream playlist");
        List<String> out = new ArrayList<>();
        Pattern uri = Pattern.compile("URI=\"([^\"]+)\"");
        for (String raw : text.split("\n")) {
            String line = raw.trim();
            if (line.startsWith("#EXT-X-KEY:") && !line.contains("METHOD=NONE") && !line.contains("METHOD=AES-128")) {
                throw new Exception("this stream uses " + line + "; only AES-128 encryption is supported (DRM isn't)");
            } else if (line.startsWith("#EXT-X-MAP:")) {
                Matcher m = uri.matcher(line);
                if (m.find()) out.add(0, new URL(new URL(base), m.group(1)).toString());
            } else if (!line.isEmpty() && !line.startsWith("#")) {
                out.add(new URL(new URL(base), line).toString());
            }
        }
        if (out.isEmpty()) throw new Exception("the playlist has no segments");
        return out;
    }
}
