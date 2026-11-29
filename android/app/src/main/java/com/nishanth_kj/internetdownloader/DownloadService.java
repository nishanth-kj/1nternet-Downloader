package com.nishanth_kj.internetdownloader;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import androidx.core.app.NotificationCompat;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Keeps HTTP workers and the torrent session alive while transfers run, and shows a
 * live progress notification with Pause all / Resume all.
 */
public class DownloadService extends Service {
    private static final String CHANNEL_ID = "idr_downloads";
    private static final String CHANNEL_DONE = "idr_finished";
    private static final int ONGOING_ID = 1;
    static final String ACTION_PAUSE_ALL = "com.nishanth_kj.internetdownloader.PAUSE_ALL";
    static final String ACTION_RESUME_ALL = "com.nishanth_kj.internetdownloader.RESUME_ALL";

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Set<String> announced = new HashSet<>();
    private boolean firstPass = true;
    private AppSettings settings;
    private FloatingBubble bubble;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            update();
            handler.postDelayed(this, 1000);
        }
    };

    public static void ensureRunning(Context context) {
        Intent intent = new Intent(context, DownloadService.class);
        if (Build.VERSION.SDK_INT >= 26) {
            context.startForegroundService(intent);
        } else {
            context.startService(intent);
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        settings = new AppSettings(this);
        bubble = new FloatingBubble(this);
        NotificationManager manager = getSystemService(NotificationManager.class);
        if (Build.VERSION.SDK_INT >= 26 && manager != null) {
            manager.createNotificationChannel(new NotificationChannel(CHANNEL_ID, "Downloads", NotificationManager.IMPORTANCE_LOW));
            manager.createNotificationChannel(new NotificationChannel(CHANNEL_DONE, "Finished downloads", NotificationManager.IMPORTANCE_DEFAULT));
        }
        startForeground(ONGOING_ID, build("Downloads running", null, 0, 0));
        TorrentEngine.get().configure(settings);
        TorrentEngine.get().start();
        registerReceiver(lowBattery, new android.content.IntentFilter(Intent.ACTION_BATTERY_LOW));
        handler.post(tick);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_PAUSE_ALL.equals(intent.getAction())) {
            NativeEngine.pauseAll();
            TorrentEngine.get().pauseAll();
            for (HlsEngine.Snapshot s : HlsEngine.get().snapshots()) HlsEngine.get().pause(s.id);
        } else if (intent != null && ACTION_RESUME_ALL.equals(intent.getAction())) {
            NativeEngine.resumeAll();
            TorrentEngine.get().resumeAll();
        }
        return START_STICKY;
    }

    /** Settings › Battery: pause everything when Android reports low battery. */
    private final android.content.BroadcastReceiver lowBattery = new android.content.BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (!settings.pauseOnLowBattery()) return;
            NativeEngine.pauseAll();
            TorrentEngine.get().pauseAll();
            NotificationManager manager = getSystemService(NotificationManager.class);
            if (manager != null) {
                manager.notify(2, new NotificationCompat.Builder(context, CHANNEL_DONE)
                        .setContentTitle("Downloads paused")
                        .setContentText("The battery is low. Resume them from the app or this notification.")
                        .setSmallIcon(R.mipmap.ic_launcher)
                        .addAction(0, "Resume all", action(ACTION_RESUME_ALL))
                        .setAutoCancel(true)
                        .build());
            }
        }
    };

    @Override
    public void onDestroy() {
        try {
            unregisterReceiver(lowBattery);
        } catch (IllegalArgumentException ignored) {
            // wasn't registered
        }
        handler.removeCallbacks(tick);
        if (bubble != null) bubble.hide();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /** Sums active downloads and speed, and posts "finished" notifications. */
    private void update() {
        int active = 0;
        long done = 0, total = 0;
        double speed = 0;
        try {
            JSONArray arr = new JSONArray(NativeEngine.getAllDownloads());
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                int status = o.getInt("status");
                String key = "h" + o.getInt("id");
                if (status == 1) {
                    active++;
                    speed += o.getDouble("speed");
                    done += o.getLong("downloaded");
                    total += o.getLong("total");
                }
                finished(key, status == 3, o.getString("filename"), o.optString("destination", null));
            }
        } catch (Exception ignored) {
            // no downloads yet, or the engine returned nothing
        }
        for (HlsEngine.Snapshot s : HlsEngine.get().snapshots()) {
            if (s.status == 1) {
                active++;
                speed += s.speed;
                done += s.downloaded;
                total += s.total;
            }
            finished("s" + s.id, s.status == 3, s.name, s.path);
        }
        for (TorrentEngine.Snapshot s : TorrentEngine.get().snapshots()) {
            if (s.status == 1) {
                active++;
                speed += s.speed;
                done += s.downloaded;
                total += s.total;
            }
            finished("t" + s.id, s.status == 3, s.name, null);
        }
        firstPass = false;
        bubble.update(settings.floatingWindow(), active, rate(speed));

        NotificationManager manager = getSystemService(NotificationManager.class);
        if (manager == null) return;
        if (!settings.progressNotification()) {
            manager.notify(ONGOING_ID, build("Downloads running", null, 0, 0));
            return;
        }
        String title = active == 0 ? "No active downloads" : active + (active == 1 ? " download" : " downloads") + " · " + rate(speed);
        String text = total > 0 ? bytes(done) + " of " + bytes(total) : null;
        int pct = total > 0 ? (int) (done * 100 / total) : 0;
        manager.notify(ONGOING_ID, build(title, text, pct, active));
    }

    /** One "finished" notification per download that finished while the app ran. */
    private void finished(String key, boolean isDone, String name, String path) {
        if (!isDone) {
            announced.remove(key);
            return;
        }
        if (announced.contains(key)) return;
        announced.add(key);
        if (firstPass) return; // already finished before
        if (path != null && settings.moveFinished()) {
            // Settings › Finished downloads: move into the phone's Downloads folder.
            new Thread(() -> FileTools.moveToDownloads(this, new java.io.File(path)), "move-finished").start();
        }
        if (!settings.notifyFinished()) return;
        NotificationManager manager = getSystemService(NotificationManager.class);
        if (manager == null) return;
        Notification n = new NotificationCompat.Builder(this, CHANNEL_DONE)
                .setContentTitle("Download finished")
                .setContentText(name)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentIntent(openApp())
                .setAutoCancel(true)
                .build();
        manager.notify(key.hashCode(), n);
    }

    private Notification build(String title, String text, int pct, int active) {
        NotificationCompat.Builder b = new NotificationCompat.Builder(this, CHANNEL_ID)
                .setContentTitle(title)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setContentIntent(openApp())
                .addAction(0, "Pause all", action(ACTION_PAUSE_ALL))
                .addAction(0, "Resume all", action(ACTION_RESUME_ALL));
        if (text != null) b.setContentText(text);
        if (active > 0) b.setProgress(100, pct, false);
        return b.build();
    }

    private PendingIntent action(String name) {
        Intent i = new Intent(this, DownloadService.class).setAction(name);
        return PendingIntent.getService(this, name.hashCode(), i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private PendingIntent openApp() {
        Intent i = new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(this, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    static String bytes(long b) {
        if (b < 1024) return b + " B";
        double v = b;
        String[] units = {"KB", "MB", "GB", "TB"};
        int u = -1;
        while (v >= 1024 && u < units.length - 1) {
            v /= 1024;
            u++;
        }
        return String.format(Locale.US, "%.1f %s", v, units[u]);
    }

    static String rate(double bytesPerSec) {
        return bytes((long) bytesPerSec) + "/s";
    }
}
