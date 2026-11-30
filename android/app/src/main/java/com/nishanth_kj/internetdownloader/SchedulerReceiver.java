package com.nishanth_kj.internetdownloader;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import java.util.Calendar;

/**
 * Scheduler (Settings › Scheduler): resumes every download at the start time and pauses
 * them at the stop time, every day. Also re-arms the alarms after the phone restarts.
 * Android may deliver these alarms a few minutes late to save battery.
 */
public class SchedulerReceiver extends BroadcastReceiver {
    static final String START = "com.nishanth_kj.internetdownloader.SCHEDULE_START";
    static final String STOP = "com.nishanth_kj.internetdownloader.SCHEDULE_STOP";

    @Override
    public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (START.equals(action)) {
            NativeEngine.resumeAll();
            TorrentEngine.get().resumeAll();
            HlsEngine.get().resumeAll();
            DirectFetch.get().resumeAll();
            try {
                DownloadService.ensureRunning(context);
            } catch (Exception ignored) {
                // Android may refuse to start the service from the background; downloads still run.
            }
        } else if (STOP.equals(action)) {
            NativeEngine.pauseAll();
            TorrentEngine.get().pauseAll();
            HlsEngine.get().pauseAll();
            DirectFetch.get().pauseAll();
        }
        // START / STOP / BOOT_COMPLETED / settings change: arm the next alarms.
        schedule(context);
        RssReceiver.schedule(context);
    }

    /** Arms (or cancels) the daily start and stop alarms from the settings. */
    public static void schedule(Context context) {
        AppSettings s = new AppSettings(context);
        AlarmManager am = context.getSystemService(AlarmManager.class);
        if (am == null) return;
        arm(context, am, START, s.schedulerOn() ? s.scheduleStart() : null);
        arm(context, am, STOP, s.schedulerOn() ? s.scheduleStop() : null);
    }

    private static void arm(Context context, AlarmManager am, String action, String hhmm) {
        Intent i = new Intent(context, SchedulerReceiver.class).setAction(action);
        PendingIntent pi = PendingIntent.getBroadcast(context, action.hashCode(), i,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        am.cancel(pi);
        int[] t = AppSettings.parseTime(hhmm);
        if (t == null) return;
        Calendar c = Calendar.getInstance();
        c.set(Calendar.HOUR_OF_DAY, t[0]);
        c.set(Calendar.MINUTE, t[1]);
        c.set(Calendar.SECOND, 0);
        c.set(Calendar.MILLISECOND, 0);
        if (c.getTimeInMillis() <= System.currentTimeMillis() + 1000) c.add(Calendar.DAY_OF_MONTH, 1);
        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, c.getTimeInMillis(), pi);
    }
}
