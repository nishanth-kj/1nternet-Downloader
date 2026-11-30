package com.nishanth_kj.internetdownloader;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.Intent;
import android.graphics.PixelFormat;
import android.graphics.drawable.GradientDrawable;
import android.provider.Settings;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.WindowManager;
import android.widget.TextView;

/**
 * Floating window (Settings › Floating window): a small bubble over other apps showing the
 * active downloads and speed. Drag it to move it; tap it to open the app. Needs the
 * "Display over other apps" permission.
 */
public final class FloatingBubble {
    private final Context context;
    private TextView view;
    private WindowManager.LayoutParams params;

    public FloatingBubble(Context context) {
        this.context = context.getApplicationContext();
    }

    public static boolean allowed(Context context) {
        return Settings.canDrawOverlays(context);
    }

    /** Shows, updates or hides the bubble. Call on the main thread. */
    public void update(boolean wanted, int active, String speed) {
        if (!wanted || active == 0 || !allowed(context)) {
            hide();
            return;
        }
        if (view == null) show();
        if (view != null) view.setText(active + " ↓ " + speed);
    }

    @SuppressLint("ClickableViewAccessibility")
    private void show() {
        WindowManager wm = context.getSystemService(WindowManager.class);
        if (wm == null) return;
        TextView t = new TextView(context);
        int pad = dp(10);
        t.setPadding(pad, dp(6), pad, dp(6));
        t.setTextColor(0xFFFFFFFF);
        t.setTextSize(13);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(0xE01A4F8B);
        bg.setCornerRadius(dp(18));
        t.setBackground(bg);
        params = new WindowManager.LayoutParams(
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
                PixelFormat.TRANSLUCENT);
        params.gravity = Gravity.TOP | Gravity.START;
        params.x = dp(12);
        params.y = dp(120);
        final float[] down = new float[4];
        final boolean[] moved = new boolean[1];
        t.setOnTouchListener((v, e) -> {
            switch (e.getAction()) {
                case MotionEvent.ACTION_DOWN:
                    down[0] = e.getRawX();
                    down[1] = e.getRawY();
                    down[2] = params.x;
                    down[3] = params.y;
                    moved[0] = false;
                    return true;
                case MotionEvent.ACTION_MOVE:
                    float dx = e.getRawX() - down[0], dy = e.getRawY() - down[1];
                    if (Math.abs(dx) > dp(4) || Math.abs(dy) > dp(4)) moved[0] = true;
                    params.x = (int) (down[2] + dx);
                    params.y = (int) (down[3] + dy);
                    wm.updateViewLayout(v, params);
                    return true;
                case MotionEvent.ACTION_UP:
                    if (!moved[0]) {
                        Intent open = new Intent(context, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        context.startActivity(open);
                    }
                    return true;
                default:
                    return false;
            }
        });
        try {
            wm.addView(t, params);
            view = t;
        } catch (Exception ignored) {
            // permission revoked meanwhile
        }
    }

    public void hide() {
        if (view == null) return;
        WindowManager wm = context.getSystemService(WindowManager.class);
        try {
            if (wm != null) wm.removeView(view);
        } catch (Exception ignored) {
            // already gone
        }
        view = null;
    }

    private int dp(int v) {
        return (int) (v * context.getResources().getDisplayMetrics().density);
    }
}
