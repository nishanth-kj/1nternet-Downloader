package com.nishanth_kj.internetdownloader;

import android.os.Bundle;
import android.util.TypedValue;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import androidx.appcompat.app.AppCompatActivity;
import com.google.android.material.materialswitch.MaterialSwitch;
import com.google.android.material.slider.Slider;

/** Settings screen, built in code (one switch or slider per setting). */
public class SettingsActivity extends AppCompatActivity {
    private AppSettings settings;
    private LinearLayout list;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setTitle("Settings");
        settings = new AppSettings(this);

        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        int pad = dp(16);
        list.setPadding(pad, pad, pad, pad);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(list);
        setContentView(scroll);

        // The app theme has no action bar, so the title is part of the page.
        TextView title = new TextView(this);
        title.setText("Settings");
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
        title.setTypeface(title.getTypeface(), android.graphics.Typeface.BOLD);
        list.addView(title);

        heading("Downloads");
        TextView connLabel = label("Connections per download: " + settings.connections());
        Slider conn = new Slider(this);
        conn.setValueFrom(1);
        conn.setValueTo(16);
        conn.setStepSize(1);
        conn.setValue(settings.connections());
        conn.addOnChangeListener((s, value, fromUser) -> {
            settings.raw().edit().putInt(AppSettings.CONNECTIONS, (int) value).apply();
            connLabel.setText("Connections per download: " + (int) value);
        });
        list.addView(conn);
        toggle(AppSettings.RENAME_DUPLICATES, "Save with a new name if the file exists",
                "Otherwise the old file is replaced", settings.renameDuplicates());
        number(AppSettings.SPEED_KBPS, "Speed limit for all downloads (KB/s, 0 = none)", settings.speedLimitKbps());
        number(AppSettings.MAX_ACTIVE, "Downloads at once (0 = no limit; others wait)", settings.maxActive());
        toggle(AppSettings.AUTO_RETRY, "Retry failed downloads", "Up to 3 times, 15 seconds apart", settings.autoRetry());
        toggle(AppSettings.KEEP_AWAKE, "Keep the phone awake while downloading", "Stops Android from pausing downloads when the screen is off", settings.keepAwake());
        if (AppSettings.sdCardDir(this) != null) {
            toggle(AppSettings.STORAGE_SD, "Save new downloads on the memory card", "Otherwise they are saved on the phone", settings.storageSd());
        }

        heading("Appearance");
        android.widget.RadioGroup theme = new android.widget.RadioGroup(this);
        String[] themeNames = {"Follow the system", "Light", "Dark"};
        for (int i = 0; i < themeNames.length; i++) {
            android.widget.RadioButton r = new android.widget.RadioButton(this);
            r.setId(android.view.View.generateViewId());
            r.setText(themeNames[i]);
            r.setTag(i);
            theme.addView(r);
            if (i == settings.theme()) r.setChecked(true);
        }
        theme.setOnCheckedChangeListener((g, id) -> {
            int chosen = (int) g.findViewById(id).getTag();
            if (chosen == settings.theme()) return;
            settings.raw().edit().putInt(AppSettings.THEME, chosen).apply();
            App.applyTheme(settings); // recreates open screens in the new theme
        });
        list.addView(theme);

        heading("Privacy");
        MaterialSwitch lock = new MaterialSwitch(this);
        lock.setText("App lock\nAsk for your fingerprint, face or screen lock to open the app");
        lock.setChecked(settings.appLock());
        lock.setLayoutParams(new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        lock.setOnCheckedChangeListener((b, on) -> {
            if (on && !App.canLock(this)) {
                b.setChecked(false);
                android.widget.Toast.makeText(this, "Set up a screen lock or fingerprint on this phone first",
                        android.widget.Toast.LENGTH_LONG).show();
                return;
            }
            settings.raw().edit().putBoolean(AppSettings.APP_LOCK, on).apply();
        });
        list.addView(lock);

        heading("Network");
        toggle(AppSettings.WIFI_ONLY, "Download on Wi-Fi only",
                "New downloads won't start on mobile data", settings.wifiOnly());

        heading("Adding downloads");
        toggle(AppSettings.CATCH_CLIPBOARD, "Offer copied links",
                "When you open the app with a link copied, ask to download it", settings.catchClipboard());

        heading("Torrents");
        toggle(AppSettings.T_DHT, "DHT (find peers without trackers)", "", settings.torrentDht());
        toggle(AppSettings.T_LSD, "Local peer discovery", "Find peers on the same network", settings.torrentLsd());
        toggle(AppSettings.T_PORT_MAPPING, "Port mapping (UPnP / NAT-PMP)", "Lets other peers connect to you", settings.torrentPortMapping());
        toggle(AppSettings.T_RANDOM_PORT, "Random port each start", "", settings.torrentRandomPort());
        toggle(AppSettings.T_SEQUENTIAL, "Download in order (sequential)", "Lets you play a video while it downloads", settings.torrentSequential());
        toggle(AppSettings.T_UTP, "µTP (uTP)", "Lighter connections that give way to other traffic", settings.torrentUtp());
        toggle(AppSettings.T_ANONYMOUS, "Anonymous mode", "Don't tell peers and trackers which app this is", settings.torrentAnonymous());
        choice(AppSettings.T_ENCRYPTION, "Encryption", new String[] {"Prefer encryption", "Require encryption", "No encryption"}, settings.torrentEncryption());
        toggle(AppSettings.T_KEEP_SEEDING, "Keep sharing after downloading", "Off: pause each torrent when it finishes", settings.torrentKeepSeeding());
        number(AppSettings.T_DOWN_KBPS, "Download limit (KB/s, 0 = none)", settings.torrentDownKbps());
        number(AppSettings.T_UP_KBPS, "Upload limit (KB/s, 0 = none)", settings.torrentUpKbps());
        number(AppSettings.T_MAX_CONN, "Maximum connections (20–1000)", settings.torrentMaxConnections());

        heading("Battery");
        toggle(AppSettings.PAUSE_LOW_BATTERY, "Pause downloads when the battery is low", "", settings.pauseOnLowBattery());
        heading("Browser");
        toggle(AppSettings.BLOCK_ADS, "Block ads and trackers", "Well-known ad and tracking domains", settings.blockAds());
        String[] engines = new String[AppSettings.SEARCH_ENGINES.length];
        for (int i = 0; i < engines.length; i++) engines[i] = AppSettings.SEARCH_ENGINES[i][0];
        choice(AppSettings.SEARCH_ENGINE, "Search with", engines, settings.searchEngine());
        toggle(AppSettings.DESKTOP_SITE, "Desktop site", "Ask pages for their desktop version", settings.desktopSite());

        heading("Scheduler");
        toggle(AppSettings.SCHED_ON, "Start and stop downloads at set times",
                "Every day; Android may run it a few minutes late", settings.schedulerOn());
        text(AppSettings.SCHED_START, "Start at (HH:MM)", settings.scheduleStart());
        text(AppSettings.SCHED_STOP, "Stop at (HH:MM, empty = never)", settings.scheduleStop());

        heading("RSS feeds");
        rssList = new LinearLayout(this);
        rssList.setOrientation(LinearLayout.VERTICAL);
        list.addView(rssList);
        renderFeeds();
        android.widget.EditText feedUrl = new android.widget.EditText(this);
        feedUrl.setHint("Feed address (https://…)");
        feedUrl.setInputType(android.text.InputType.TYPE_TEXT_VARIATION_URI);
        list.addView(feedUrl);
        android.widget.EditText feedWords = new android.widget.EditText(this);
        feedWords.setHint("Title must contain (words, optional)");
        list.addView(feedWords);
        android.widget.Button addFeed = new android.widget.Button(this);
        addFeed.setText("Add feed");
        addFeed.setOnClickListener(v -> {
            String u = feedUrl.getText().toString().trim();
            if (!u.startsWith("http://") && !u.startsWith("https://")) {
                android.widget.Toast.makeText(this, "The feed address must start with http:// or https://", android.widget.Toast.LENGTH_LONG).show();
                return;
            }
            try {
                org.json.JSONArray feeds = settings.rssFeeds();
                feeds.put(new org.json.JSONObject().put("url", u).put("words", feedWords.getText().toString().trim()));
                settings.raw().edit().putString(AppSettings.RSS_FEEDS, feeds.toString()).apply();
            } catch (org.json.JSONException ignored) {
                return;
            }
            feedUrl.setText("");
            feedWords.setText("");
            renderFeeds();
            // First read only remembers what's there; new items after that are downloaded.
            new Thread(() -> RssReceiver.checkNow(getApplicationContext()), "rss-first").start();
        });
        list.addView(addFeed);
        label("Feeds are checked about every 30 minutes. Only items that appear after a feed is added are downloaded.");

        heading("Floating window");
        MaterialSwitch floating = new MaterialSwitch(this);
        floating.setText("Show a speed bubble over other apps\nTap it to open the app; drag to move it");
        floating.setChecked(settings.floatingWindow() && FloatingBubble.allowed(this));
        floating.setLayoutParams(new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        floating.setOnCheckedChangeListener((b, on) -> {
            if (on && !FloatingBubble.allowed(this)) {
                b.setChecked(false);
                android.widget.Toast.makeText(this, "Allow \"Display over other apps\", then turn this on again", android.widget.Toast.LENGTH_LONG).show();
                startActivity(new android.content.Intent(android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                        android.net.Uri.parse("package:" + getPackageName())));
                return;
            }
            settings.raw().edit().putBoolean(AppSettings.FLOATING, on).apply();
        });
        list.addView(floating);

        heading("Finished downloads");
        if (FileTools.canMoveToDownloads()) {
            toggle(AppSettings.MOVE_FINISHED, "Move finished files to Download/" + FileTools.PUBLIC_FOLDER,
                    "Other apps (gallery, files, players) can see them there", settings.moveFinished());
        }
        number(AppSettings.REMOVE_AFTER_DAYS, "Remove from the list after (days, 0 = never; files are kept)", settings.removeAfterDays());

        heading("Notifications");
        toggle(AppSettings.PROGRESS_NOTIFICATION, "Show progress",
                "Speed and active downloads, with Pause all / Resume all", settings.progressNotification());
        toggle(AppSettings.NOTIFY_FINISHED, "Notify when a download finishes", "", settings.notifyFinished());
    }

    private LinearLayout rssList;

    private void renderFeeds() {
        rssList.removeAllViews();
        org.json.JSONArray feeds = settings.rssFeeds();
        if (feeds.length() == 0) {
            TextView none = new TextView(this);
            none.setText("No feeds yet.");
            rssList.addView(none);
        }
        for (int i = 0; i < feeds.length(); i++) {
            final int index = i;
            org.json.JSONObject f = feeds.optJSONObject(i);
            if (f == null) continue;
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            TextView t = new TextView(this);
            String words = f.optString("words");
            t.setText(f.optString("url") + (words.isEmpty() ? "" : "\nwith: " + words));
            t.setLayoutParams(new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
            android.widget.Button remove = new android.widget.Button(this);
            remove.setText("Remove");
            remove.setOnClickListener(v -> {
                org.json.JSONArray all = settings.rssFeeds();
                all.remove(index);
                settings.raw().edit().putString(AppSettings.RSS_FEEDS, all.toString()).apply();
                renderFeeds();
            });
            row.addView(t);
            row.addView(remove);
            rssList.addView(row);
        }
    }

    /** One option out of several (radio buttons), stored as its index. */
    private void choice(String key, String title, String[] options, int selected) {
        label(title);
        android.widget.RadioGroup g = new android.widget.RadioGroup(this);
        for (int i = 0; i < options.length; i++) {
            android.widget.RadioButton b = new android.widget.RadioButton(this);
            b.setId(android.view.View.generateViewId());
            b.setText(options[i]);
            b.setTag(i);
            g.addView(b);
            if (i == selected) b.setChecked(true);
        }
        g.setOnCheckedChangeListener((group, id) -> settings.raw().edit().putInt(key, (int) group.findViewById(id).getTag()).apply());
        list.addView(g);
    }

    private void text(String key, String title, String value) {
        label(title);
        android.widget.EditText e = new android.widget.EditText(this);
        e.setText(value);
        e.setSingleLine(true);
        e.addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void afterTextChanged(android.text.Editable s) {
                settings.raw().edit().putString(key, s.toString().trim()).apply();
            }
        });
        list.addView(e);
    }

    private void heading(String text) {
        TextView t = new TextView(this);
        t.setText(text);
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        t.setPadding(0, dp(18), 0, dp(6));
        t.setTypeface(t.getTypeface(), android.graphics.Typeface.BOLD);
        list.addView(t);
    }

    private TextView label(String text) {
        TextView t = new TextView(this);
        t.setText(text);
        list.addView(t);
        return t;
    }

    private void toggle(String key, String title, String hint, boolean value) {
        MaterialSwitch sw = new MaterialSwitch(this);
        sw.setText(hint.isEmpty() ? title : title + "\n" + hint);
        sw.setChecked(value);
        sw.setLayoutParams(new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        sw.setOnCheckedChangeListener((b, on) -> settings.raw().edit().putBoolean(key, on).apply());
        list.addView(sw);
    }

    private void number(String key, String title, int value) {
        label(title);
        android.widget.EditText e = new android.widget.EditText(this);
        e.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);
        e.setText(String.valueOf(value));
        e.addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void afterTextChanged(android.text.Editable s) {
                try {
                    settings.raw().edit().putInt(key, Integer.parseInt(s.toString().trim())).apply();
                } catch (NumberFormatException ignored) {
                    // keep the last valid value
                }
            }
        });
        list.addView(e);
    }

    @Override
    protected void onPause() {
        super.onPause();
        // Push changed torrent options to the running session.
        TorrentEngine.get().configure(settings);
        App.applySpeedLimit(settings);
        SchedulerReceiver.schedule(this);
        RssReceiver.schedule(this);
    }

    private int dp(int v) {
        return (int) (v * getResources().getDisplayMetrics().density);
    }
}
