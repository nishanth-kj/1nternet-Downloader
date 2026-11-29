package com.nishanth_kj.internetdownloader;

import android.util.Log;
import java.io.File;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import org.libtorrent4j.AnnounceEntry;
import org.libtorrent4j.SessionManager;
import org.libtorrent4j.SessionParams;
import org.libtorrent4j.SettingsPack;
import org.libtorrent4j.Sha1Hash;
import org.libtorrent4j.swig.settings_pack;
import org.libtorrent4j.swig.torrent_flags_t;
import org.libtorrent4j.TorrentFlags;
import org.libtorrent4j.TorrentHandle;
import org.libtorrent4j.TorrentInfo;
import org.libtorrent4j.TorrentStatus;

/**
 * Android BitTorrent engine. Independent from core/; wraps libtorrent4j
 * (same libtorrent 2.x family the desktop app uses).
 */
public final class TorrentEngine {
    private static final String TAG = "IDR_Torrent";
    private static final int ID_BASE = 100000;
    private static final TorrentEngine INSTANCE = new TorrentEngine();

    public static TorrentEngine get() {
        return INSTANCE;
    }

    /** Torrent ids are 100001–199999. HLS starts at 200000. */
    public static boolean owns(int id) {
        return id > ID_BASE && id < 200000;
    }

    public static final class Snapshot {
        public int id;
        public String source;
        public String saveDir;
        public String name;
        public long downloaded;
        public long total;
        public double speed;
        public int status;
        public int peers;
        public int seeds;
    }

    private static final class Task {
        int id;
        String source;
        String saveDir;
        String name;
        Sha1Hash hash;
    }

    private final SessionManager session = new SessionManager();
    private final Map<Integer, Task> tasks = new LinkedHashMap<>();
    private int nextId = ID_BASE;
    private boolean started;
    /** Torrent options from Settings (applied on start and whenever they change). */
    private volatile boolean sequential;
    private volatile boolean keepSeeding = true;
    private final Set<Integer> pausedWhenFinished = new HashSet<>();
    private SettingsPack pending;

    private TorrentEngine() {}

    public synchronized void start() {
        if (started && session.isRunning()) return;
        SettingsPack pack = pending != null ? pending : defaultPack();
        session.start(new SessionParams(pack));
        started = true;
    }

    private static SettingsPack defaultPack() {
        SettingsPack pack = new SettingsPack();
        pack.setEnableDht(true);
        pack.listenInterfaces("0.0.0.0:6881");
        return pack;
    }

    /** Applies Settings › Torrents to the running session (or the next start). */
    public synchronized void configure(AppSettings s) {
        SettingsPack pack = new SettingsPack();
        pack.setBoolean(settings_pack.bool_types.enable_dht.swigValue(), s.torrentDht());
        pack.setBoolean(settings_pack.bool_types.enable_lsd.swigValue(), s.torrentLsd());
        pack.setBoolean(settings_pack.bool_types.enable_upnp.swigValue(), s.torrentPortMapping());
        pack.setBoolean(settings_pack.bool_types.enable_natpmp.swigValue(), s.torrentPortMapping());
        int port = s.torrentRandomPort() ? 0 : 6881;
        pack.setString(settings_pack.string_types.listen_interfaces.swigValue(), "0.0.0.0:" + port + ",[::]:" + port);
        pack.setInteger(settings_pack.int_types.download_rate_limit.swigValue(), s.torrentDownKbps() * 1024);
        pack.setInteger(settings_pack.int_types.upload_rate_limit.swigValue(), s.torrentUpKbps() * 1024);
        pack.setInteger(settings_pack.int_types.connections_limit.swigValue(), s.torrentMaxConnections());
        pack.setBoolean(settings_pack.bool_types.enable_outgoing_utp.swigValue(), s.torrentUtp());
        pack.setBoolean(settings_pack.bool_types.enable_incoming_utp.swigValue(), s.torrentUtp());
        pack.setBoolean(settings_pack.bool_types.anonymous_mode.swigValue(), s.torrentAnonymous());
        // libtorrent policy: 0 = forced, 1 = enabled, 2 = disabled
        int policy = s.torrentEncryption() == 1 ? 0 : s.torrentEncryption() == 2 ? 2 : 1;
        pack.setInteger(settings_pack.int_types.out_enc_policy.swigValue(), policy);
        pack.setInteger(settings_pack.int_types.in_enc_policy.swigValue(), policy);
        sequential = s.torrentSequential();
        keepSeeding = s.torrentKeepSeeding();
        pending = pack;
        if (started && session.isRunning()) session.applySettings(pack);
    }

    /** Adds a tracker to a torrent. False if the torrent isn't loaded. */
    public synchronized boolean addTracker(int id, String url) {
        Task task = tasks.get(id);
        if (task == null || task.hash == null) return false;
        TorrentHandle h = session.find(task.hash);
        if (h == null || !h.isValid()) return false;
        h.addTracker(new AnnounceEntry(url.trim()));
        h.forceReannounce();
        return true;
    }

    public synchronized int add(String source, File saveDir) {
        start();
        if (saveDir != null) {
            //noinspection ResultOfMethodCallIgnored
            saveDir.mkdirs();
        }

        Task task = new Task();
        task.id = ++nextId;
        task.source = source;
        task.saveDir = saveDir.getAbsolutePath();
        task.name = nameFromSource(source);

        try {
            if (source.toLowerCase(Locale.US).startsWith("magnet:")) {
                task.hash = hashFromMagnet(source);
                session.download(source, saveDir, new torrent_flags_t());
            } else {
                TorrentInfo info = new TorrentInfo(new File(source));
                if (!info.isValid()) return -1;
                task.hash = info.infoHash();
                task.name = info.name();
                session.download(info, saveDir);
            }
        } catch (Exception e) {
            Log.e(TAG, "Failed to add torrent", e);
            return -1;
        }

        tasks.put(task.id, task);
        if (sequential) {
            TorrentHandle handle = handleFor(task.id);
            if (handle != null && handle.isValid()) handle.setFlags(TorrentFlags.SEQUENTIAL_DOWNLOAD);
        }
        return task.id;
    }

    public synchronized void pause(int id) {
        TorrentHandle handle = handleFor(id);
        if (handle != null && handle.isValid()) handle.pause();
    }

    public synchronized void resume(int id) {
        TorrentHandle handle = handleFor(id);
        if (handle != null && handle.isValid()) handle.resume();
    }

    public synchronized void remove(int id) {
        Task task = tasks.get(id);
        if (task == null) return;
        TorrentHandle handle = handleFor(task);
        tasks.remove(id);
        pausedWhenFinished.remove(id);
        if (handle != null && handle.isValid()) session.remove(handle);
    }

    /** Drops every torrent for this magnet or .torrent path. */
    public synchronized void removeSource(String source) {
        if (source == null || source.isEmpty()) return;
        List<Integer> ids = new ArrayList<>();
        for (Task task : tasks.values()) {
            if (source.equals(task.source)) ids.add(task.id);
        }
        for (int id : ids) remove(id);
    }

    public synchronized void pauseAll() {
        for (Task task : tasks.values()) {
            TorrentHandle handle = handleFor(task);
            if (handle != null && handle.isValid()) handle.pause();
        }
    }

    public synchronized void resumeAll() {
        for (Task task : tasks.values()) {
            TorrentHandle handle = handleFor(task);
            if (handle != null && handle.isValid()) handle.resume();
        }
    }

    public synchronized List<Snapshot> snapshots() {
        List<Snapshot> out = new ArrayList<>();
        for (Task task : tasks.values()) {
            Snapshot snap = new Snapshot();
            snap.id = task.id;
            snap.source = task.source;
            snap.saveDir = task.saveDir;
            snap.name = task.name;
            snap.status = 1;

            TorrentHandle handle = handleFor(task);
            if (handle != null && handle.isValid()) {
                TorrentStatus st = handle.status();
                // "Keep seeding" off: pause once when the download completes.
                if (!keepSeeding && st.isFinished() && !pausedWhenFinished.contains(task.id)) {
                    pausedWhenFinished.add(task.id);
                    handle.pause();
                }
                if (st.name() != null && !st.name().isEmpty()) {
                    task.name = st.name();
                    snap.name = st.name();
                }
                snap.total = st.totalWanted();
                snap.downloaded = st.totalWantedDone();
                snap.speed = st.downloadPayloadRate();
                snap.peers = st.numPeers();
                snap.seeds = st.numSeeds();
                boolean paused = !st.flags().and_(TorrentFlags.PAUSED).eq(new torrent_flags_t());
                if (paused) {
                    snap.status = 2;
                } else if (st.isFinished() || st.isSeeding()) {
                    snap.status = 3;
                    snap.speed = 0;
                } else {
                    snap.status = 1;
                }
            }
            out.add(snap);
        }
        return out;
    }

    public static boolean isTorrentSource(String source) {
        if (source == null) return false;
        String lower = source.toLowerCase(Locale.US);
        return lower.startsWith("magnet:") || lower.contains(".torrent");
    }

    private TorrentHandle handleFor(int id) {
        Task task = tasks.get(id);
        return task == null ? null : handleFor(task);
    }

    private TorrentHandle handleFor(Task task) {
        if (task.hash == null) return null;
        return session.find(task.hash);
    }

    private static Sha1Hash hashFromMagnet(String magnet) {
        String lower = magnet.toLowerCase(Locale.US);
        int idx = lower.indexOf("btih:");
        if (idx < 0) return null;
        String token = magnet.substring(idx + 5);
        int amp = token.indexOf('&');
        if (amp >= 0) token = token.substring(0, amp);
        if (token.length() == 40) {
            try {
                return Sha1Hash.parseHex(token);
            } catch (IllegalArgumentException e) {
                return null;
            }
        }
        return null;
    }

    private static String nameFromSource(String source) {
        if (source == null) return "torrent";
        if (source.toLowerCase(Locale.US).startsWith("magnet:")) return "magnet_download";
        int slash = source.lastIndexOf('/');
        String name = slash >= 0 ? source.substring(slash + 1) : source;
        if (name.toLowerCase(Locale.US).endsWith(".torrent")) {
            name = name.substring(0, name.length() - 8);
        }
        return name.isEmpty() ? "torrent" : name;
    }
}
