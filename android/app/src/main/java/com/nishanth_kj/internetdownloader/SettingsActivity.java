package com.nishanth_kj.internetdownloader;

import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.WebStorage;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;
import android.widget.Toast;
import androidx.appcompat.app.AlertDialog;
import androidx.appcompat.app.AppCompatActivity;
import androidx.appcompat.widget.SwitchCompat;
import java.io.File;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * 1DM-style Settings: grouped cards with a switch, value, or dialog on every option.
 * Built from XML rows (SwitchCompat / SeekBar) so Material3 widgets cannot crash the screen.
 */
public class SettingsActivity extends AppCompatActivity {
    private static final String TAG = "Settings";
    private static final String[] THEME_NAMES = {"Follow the system", "Light", "Dark"};
    private static final String[] ENCRYPTION_NAMES = {"Prefer encryption", "Require encryption", "No encryption"};

    private AppSettings settings;
    private LinearLayout list;
    private LinearLayout currentCard;
    private LinearLayout rssList;
    private boolean suppressSwitch;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setTitle("Settings");
        settings = new AppSettings(this);
        try {
            setContentView(R.layout.activity_settings);
            list = findViewById(R.id.settingsList);
            View back = findViewById(R.id.btnSettingsBack);
            if (back != null) back.setOnClickListener(v -> finish());
            if (list == null) throw new IllegalStateException("settingsList missing");
            buildAll();
        } catch (Throwable t) {
            Log.e(TAG, "settings layout", t);
            buildEmergencyUi();
        }
    }

    private void buildEmergencyUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(getColor(R.color.classic_chrome));
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setBackgroundColor(getColor(R.color.classic_blue));
        bar.setPadding(dp(12), dp(14), dp(12), dp(14));
        TextView title = new TextView(this);
        title.setText("Settings");
        title.setTextColor(getColor(R.color.classic_white));
        title.setTextSize(18);
        bar.addView(title);
        root.addView(bar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        ScrollView sv = new ScrollView(this);
        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        sv.addView(list);
        root.addView(sv, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        setContentView(root);
        try {
            buildAll();
        } catch (Throwable t) {
            Log.e(TAG, "emergency settings", t);
            TextView err = new TextView(this);
            err.setText("Couldn't load settings: " + t.getMessage());
            err.setTextColor(getColor(R.color.classic_danger));
            err.setPadding(dp(16), dp(16), dp(16), dp(16));
            list.addView(err);
        }
    }

    private void buildAll() {
        list.removeAllViews();
        section(R.drawable.ic_download, "Downloads", this::buildDownloads);
        section(R.drawable.ic_apps, "Appearance", this::buildAppearance);
        section(R.drawable.ic_lock, "Privacy", this::buildPrivacy);
        section(R.drawable.ic_wifi, "Network", this::buildNetwork);
        section(R.drawable.ic_link, "Adding downloads", this::buildAdding);
        section(R.drawable.ic_torrent, "Torrents", this::buildTorrents);
        section(R.drawable.ic_search, "Torrent search", this::buildSearch);
        section(R.drawable.ic_battery, "Battery", this::buildBattery);
        section(R.drawable.ic_browser, "Browser", this::buildBrowser);
        section(R.drawable.ic_schedule, "Scheduler", this::buildScheduler);
        section(R.drawable.ic_link, "RSS feeds", this::buildRss);
        section(R.drawable.ic_open_in_new, "Floating window", this::buildFloating);
        section(R.drawable.ic_folder, "Finished downloads", this::buildFinished);
        section(R.drawable.ic_notifications, "Notifications", this::buildNotifications);
        section(R.drawable.ic_info, "About", this::buildAbout);
    }

    private void section(int icon, String title, Runnable body) {
        try {
            View header = getLayoutInflater().inflate(R.layout.item_setting_section, list, false);
            ((ImageView) header.findViewById(R.id.ivSectionIcon)).setImageResource(icon);
            ((TextView) header.findViewById(R.id.tvSectionTitle)).setText(title);
            list.addView(header);

            currentCard = new LinearLayout(this);
            currentCard.setOrientation(LinearLayout.VERTICAL);
            currentCard.setBackgroundResource(R.drawable.bg_settings_card);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            int m = dp(12);
            lp.setMargins(m, 0, m, dp(4));
            list.addView(currentCard, lp);
            body.run();
        } catch (Throwable t) {
            Log.e(TAG, "section " + title, t);
            TextView err = new TextView(this);
            err.setText("Couldn't load " + title + ": " + t.getMessage());
            err.setTextColor(getColor(R.color.classic_danger));
            err.setPadding(dp(16), dp(8), dp(16), dp(8));
            list.addView(err);
        }
    }

    private void buildDownloads() {
        addSeek(AppSettings.CONNECTIONS, "Connections per download",
                "More connections can be faster on large files",
                1, 16, settings.connections(), v -> v + " connections");
        addSwitch(AppSettings.RENAME_DUPLICATES, "Rename if the file exists",
                "Otherwise the old file is replaced", settings.renameDuplicates());
        addNumber(AppSettings.SPEED_KBPS, "Speed limit",
                "Total HTTP speed in KB/s. 0 = no limit", settings.speedLimitKbps(), "KB/s");
        addNumber(AppSettings.MAX_ACTIVE, "Downloads at once",
                "Others wait their turn. 0 = no limit", settings.maxActive(), "");
        addNumber(AppSettings.MIN_BATTERY, "Don't start below battery",
                "% while not charging. 0 = no limit", settings.minBattery(), "");
        addText(AppSettings.PROXY, "Proxy", "http://host:port or socks5://host:port (empty = none)", settings.proxy());
        addText(AppSettings.USER_AGENT, "User agent", "Empty = the app's own", settings.userAgent());
        addNumber(AppSettings.CONNECT_TIMEOUT, "Connection timeout",
                "Seconds to wait for a server to answer", settings.connectTimeout(), "s");
        addText(AppSettings.EXTRA_HEADERS, "Extra request headers", "Name: value | Other: value", settings.extraHeaders());
        addSwitch(AppSettings.WIFI_LOCK, "Keep Wi-Fi on while downloading",
                "Stops Wi-Fi from sleeping during downloads", settings.wifiLock());
        addText(AppSettings.CLIP_SKIP_TYPES, "Don't offer copied links for", "File types, e.g. html php", settings.clipSkipTypes());
        addSwitch(AppSettings.AUTO_RESTART, "Restart links that can't resume",
                "From the beginning, once, when such a download fails", settings.autoRestartNonResumable());
        addSwitch(AppSettings.AUTO_RETRY, "Retry failed downloads",
                "Up to 3 times, 15 seconds apart", settings.autoRetry());
        addSwitch(AppSettings.KEEP_AWAKE, "Keep the phone awake while downloading",
                "Stops Android from pausing downloads when the screen is off", settings.keepAwake());
        File dir = AppSettings.downloadDir(this);
        addAction("Download folder",
                dir != null ? dir.getAbsolutePath() : "Unavailable",
                null, () -> Toast.makeText(this,
                        dir != null ? dir.getAbsolutePath() : "No folder", Toast.LENGTH_LONG).show());
        if (AppSettings.sdCardDir(this) != null) {
            addSwitch(AppSettings.STORAGE_SD, "Save new downloads on the memory card",
                    "Otherwise they are saved on the phone", settings.storageSd());
        }
    }

    private void buildAppearance() {
        addChoice(AppSettings.THEME, "Theme", THEME_NAMES, settings.theme(), chosen -> {
            settings.raw().edit().putInt(AppSettings.THEME, chosen).apply();
            App.applyTheme(settings);
        });
    }

    private void buildPrivacy() {
        addSwitch(AppSettings.APP_LOCK, "App lock",
                "Ask for fingerprint, face or screen lock to open the app",
                settings.appLock(), on -> {
                    if (on && !App.canLock(this)) {
                        Toast.makeText(this, "Set up a screen lock or fingerprint on this phone first",
                                Toast.LENGTH_LONG).show();
                        return false;
                    }
                    return true;
                });
        addAction("Clear browsing data", "Cookies, cache and history from the built-in browser",
                null, this::clearBrowsingData);
    }

    private void buildNetwork() {
        addSwitch(AppSettings.WIFI_ONLY, "Download on Wi-Fi only",
                "New downloads will not start on mobile data", settings.wifiOnly());
    }

    private void buildAdding() {
        addSwitch(AppSettings.CATCH_CLIPBOARD, "Offer copied links",
                "When you open the app with a link copied, ask to download it", settings.catchClipboard());
    }

    private void buildTorrents() {
        addSwitch(AppSettings.T_DHT, "DHT",
                "Find peers without trackers", settings.torrentDht());
        addSwitch(AppSettings.T_LSD, "Local peer discovery",
                "Find peers on the same network", settings.torrentLsd());
        addSwitch(AppSettings.T_PORT_MAPPING, "Port mapping (UPnP / NAT-PMP)",
                "Lets other peers connect to you", settings.torrentPortMapping());
        addSwitch(AppSettings.T_RANDOM_PORT, "Random port each start",
                "Pick a new listen port when the app starts", settings.torrentRandomPort());
        addSwitch(AppSettings.T_SEQUENTIAL, "Download in order",
                "Lets you play a video while it downloads", settings.torrentSequential());
        addSwitch(AppSettings.T_UTP, "µTP (uTP)",
                "Lighter connections that give way to other traffic", settings.torrentUtp());
        addSwitch(AppSettings.T_ANONYMOUS, "Anonymous mode",
                "Don't tell peers and trackers which app this is", settings.torrentAnonymous());
        addChoice(AppSettings.T_ENCRYPTION, "Encryption", ENCRYPTION_NAMES, settings.torrentEncryption(),
                chosen -> settings.raw().edit().putInt(AppSettings.T_ENCRYPTION, chosen).apply());
        addSwitch(AppSettings.T_KEEP_SEEDING, "Keep sharing after downloading",
                "Off: pause each torrent when it finishes", settings.torrentKeepSeeding());
        addNumber(AppSettings.T_DOWN_KBPS, "Torrent download limit",
                "KB/s, 0 = none", settings.torrentDownKbps(), "KB/s");
        addNumber(AppSettings.T_UP_KBPS, "Torrent upload limit",
                "KB/s, 0 = none", settings.torrentUpKbps(), "KB/s");
        addNumber(AppSettings.T_MAX_CONN, "Maximum connections",
                "20–1000", settings.torrentMaxConnections(), "");
    }

    private void buildSearch() {
        addAction("Public indexes", TorrentSearch.SOURCE_SUMMARY, null, null);
        addText(AppSettings.JACKETT_URL, "Jackett address",
                "Optional. Example: http://127.0.0.1:9117", settings.jackettUrl());
        addText(AppSettings.JACKETT_KEY, "Jackett API key",
                "Used with the address above for extra torrent indexes", settings.jackettKey());
    }

    private void buildBattery() {
        addSwitch(AppSettings.PAUSE_LOW_BATTERY, "Pause downloads when the battery is low",
                "Resumes when the phone is charging or the battery recovers", settings.pauseOnLowBattery());
        addAction("Battery optimization",
                "Allow unrestricted background so downloads keep going",
                "Open", () -> {
                    try {
                        startActivity(new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS));
                    } catch (Exception e) {
                        Toast.makeText(this, "Open system Settings › Battery", Toast.LENGTH_LONG).show();
                    }
                });
    }

    private void buildBrowser() {
        addSwitch(AppSettings.BLOCK_ADS, "Block ads and trackers",
                "Well-known ad and tracking domains", settings.blockAds());
        String[] engines = new String[AppSettings.SEARCH_ENGINES.length];
        for (int i = 0; i < engines.length; i++) engines[i] = AppSettings.SEARCH_ENGINES[i][0];
        addChoice(AppSettings.SEARCH_ENGINE, "Search engine", engines, settings.searchEngine(),
                chosen -> settings.raw().edit().putInt(AppSettings.SEARCH_ENGINE, chosen).apply());
        addSwitch(AppSettings.DESKTOP_SITE, "Desktop site",
                "Ask pages for their desktop version", settings.desktopSite());
        addAction("Homepage", settings.browserHome(), null, null);
    }

    private void buildScheduler() {
        addSwitch(AppSettings.SCHED_ON, "Start and stop downloads at set times",
                "Every day. Android may run it a few minutes late", settings.schedulerOn());
        addText(AppSettings.SCHED_START, "Start at", "HH:MM", settings.scheduleStart());
        addText(AppSettings.SCHED_STOP, "Stop at", "HH:MM, empty = never", settings.scheduleStop());
    }

    private void buildRss() {
        rssList = new LinearLayout(this);
        rssList.setOrientation(LinearLayout.VERTICAL);
        currentCard.addView(rssList);
        renderFeeds();
        addAction("Add RSS feed", "Checked about every 30 minutes. Only new items after you add a feed are downloaded.",
                null, this::showAddFeedDialog);
    }

    private void buildFloating() {
        addSwitch(AppSettings.FLOATING, "Speed bubble over other apps",
                "Tap it to open the app; drag to move it",
                settings.floatingWindow() && FloatingBubble.allowed(this), on -> {
                    if (on && !FloatingBubble.allowed(this)) {
                        Toast.makeText(this, "Allow \"Display over other apps\", then turn this on again",
                                Toast.LENGTH_LONG).show();
                        startActivity(new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                                Uri.parse("package:" + getPackageName())));
                        return false;
                    }
                    return true;
                });
    }

    private void buildFinished() {
        if (FileTools.canMoveToDownloads()) {
            addSwitch(AppSettings.MOVE_FINISHED, "Move finished files to Download/" + FileTools.PUBLIC_FOLDER,
                    "Other apps (gallery, files, players) can see them there", settings.moveFinished());
        }
        addNumber(AppSettings.REMOVE_AFTER_DAYS, "Remove from the list after",
                "Days. 0 = never. Files are kept", settings.removeAfterDays(), "days");
    }

    private void buildNotifications() {
        addSwitch(AppSettings.PROGRESS_NOTIFICATION, "Show live progress",
                "A summary plus one notification per file: percent, size, speed, Pause / Resume",
                settings.progressNotification());
        addSwitch(AppSettings.NOTIFY_FAILED, "Notify when a download fails",
                "After its retries run out", settings.notifyFailed());
        addSwitch(AppSettings.VIBRATE_FINISHED, "Vibrate when a download finishes",
                "A short buzz", settings.vibrateFinished());
        addSwitch(AppSettings.NOTIFY_FINISHED, "Notify when a download finishes",
                "One notification per completed file, with its name and size", settings.notifyFinished());
        addAction("Notification permission",
                "Android must allow this app to show progress and finished alerts",
                "Open", () -> {
                    Intent i = new Intent();
                    if (Build.VERSION.SDK_INT >= 26) {
                        i.setAction(Settings.ACTION_APP_NOTIFICATION_SETTINGS);
                        i.putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName());
                    } else {
                        i.setAction(Settings.ACTION_APPLICATION_DETAILS_SETTINGS);
                        i.setData(Uri.parse("package:" + getPackageName()));
                    }
                    try {
                        startActivity(i);
                    } catch (Exception e) {
                        Toast.makeText(this, "Open system Settings › Notifications", Toast.LENGTH_LONG).show();
                    }
                });
    }

    private void buildAbout() {
        String versionName = "1.0.0";
        try {
            versionName = getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (Exception ignored) {
        }
        final String version = versionName;
        addAction("1nternet Downloader", "HTTP segmented downloads, BitTorrent and a built-in browser",
                "v" + version, () -> new AlertDialog.Builder(this)
                        .setTitle("About 1nternet Downloader")
                        .setMessage("1nternet Downloader v" + version
                                + "\n\nHTTP segmented downloads and BitTorrent/magnet on Android, plus pause, resume, browser grabber, and SQLite history.")
                        .setPositiveButton("OK", null)
                        .show());
    }

    private void renderFeeds() {
        if (rssList == null) return;
        rssList.removeAllViews();
        JSONArray feeds = settings.rssFeeds();
        if (feeds.length() == 0) {
            TextView none = new TextView(this);
            none.setText("No feeds yet.");
            none.setTextColor(getColor(R.color.classic_muted));
            none.setPadding(dp(16), dp(12), dp(16), dp(12));
            rssList.addView(none);
            return;
        }
        for (int i = 0; i < feeds.length(); i++) {
            final int index = i;
            JSONObject f = feeds.optJSONObject(i);
            if (f == null) continue;
            String words = f.optString("words");
            String summary = words.isEmpty() ? "All items" : "Title must contain: " + words;
            View row = inflateAction(f.optString("url"), summary, "Remove");
            row.setOnClickListener(v -> new AlertDialog.Builder(this)
                    .setTitle("Remove feed?")
                    .setMessage(f.optString("url"))
                    .setNegativeButton("Cancel", null)
                    .setPositiveButton("Remove", (d, w) -> {
                        JSONArray all = settings.rssFeeds();
                        if (index >= 0 && index < all.length()) all.remove(index);
                        settings.raw().edit().putString(AppSettings.RSS_FEEDS, all.toString()).apply();
                        renderFeeds();
                    })
                    .show());
            rssList.addView(row);
            if (i < feeds.length() - 1) rssList.addView(divider());
        }
    }

    private void showAddFeedDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        int pad = dp(20);
        box.setPadding(pad, dp(8), pad, 0);
        EditText url = new EditText(this);
        url.setHint("Feed address (https://…)");
        url.setInputType(InputType.TYPE_TEXT_VARIATION_URI);
        EditText words = new EditText(this);
        words.setHint("Title must contain (optional)");
        box.addView(url);
        box.addView(words);
        new AlertDialog.Builder(this)
                .setTitle("Add RSS feed")
                .setView(box)
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Add", (d, w) -> {
                    String u = url.getText().toString().trim();
                    if (!u.startsWith("http://") && !u.startsWith("https://")) {
                        Toast.makeText(this, "The feed address must start with http:// or https://",
                                Toast.LENGTH_LONG).show();
                        return;
                    }
                    try {
                        JSONArray feeds = settings.rssFeeds();
                        feeds.put(new JSONObject().put("url", u).put("words", words.getText().toString().trim()));
                        settings.raw().edit().putString(AppSettings.RSS_FEEDS, feeds.toString()).apply();
                    } catch (JSONException ignored) {
                        return;
                    }
                    renderFeeds();
                    new Thread(() -> RssReceiver.checkNow(getApplicationContext()), "rss-first").start();
                })
                .show();
    }

    private void clearBrowsingData() {
        new AlertDialog.Builder(this)
                .setTitle("Clear browsing data?")
                .setMessage("Cookies, cache and history from the built-in browser will be removed.")
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Clear", (d, w) -> {
                    CookieManager.getInstance().removeAllCookies(null);
                    CookieManager.getInstance().flush();
                    WebStorage.getInstance().deleteAllData();
                    settings.raw().edit().putString(AppSettings.HISTORY, "[]").apply();
                    Toast.makeText(this, "Browsing data cleared", Toast.LENGTH_SHORT).show();
                })
                .show();
    }

    private void addSwitch(String key, String title, String summary, boolean value) {
        addSwitch(key, title, summary, value, null);
    }

    private void addSwitch(String key, String title, String summary, boolean value, AllowChange allow) {
        addDivider();
        try {
            View row = getLayoutInflater().inflate(R.layout.item_setting_switch, currentCard, false);
            ((TextView) row.findViewById(R.id.tvSettingTitle)).setText(title);
            TextView sum = row.findViewById(R.id.tvSettingSummary);
            if (summary == null || summary.isEmpty()) sum.setVisibility(View.GONE);
            else sum.setText(summary);
            SwitchCompat sw = row.findViewById(R.id.swSetting);
            sw.setShowText(false);
            sw.setTextOn("");
            sw.setTextOff("");
            sw.setChecked(value);
            sw.setOnCheckedChangeListener((b, on) -> {
                if (suppressSwitch) return;
                if (allow != null && !allow.ok(on)) {
                    suppressSwitch = true;
                    b.setChecked(!on);
                    suppressSwitch = false;
                    return;
                }
                settings.raw().edit().putBoolean(key, on).apply();
            });
            row.setOnClickListener(v -> sw.setChecked(!sw.isChecked()));
            currentCard.addView(row);
        } catch (Throwable t) {
            Log.e(TAG, "switch " + key, t);
            addSwitchFallback(key, title, summary, value, allow);
        }
    }

    private void addSwitchFallback(String key, String title, String summary, boolean value, AllowChange allow) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setPadding(dp(16), dp(10), dp(12), dp(10));
        row.setGravity(android.view.Gravity.CENTER_VERTICAL);
        LinearLayout texts = new LinearLayout(this);
        texts.setOrientation(LinearLayout.VERTICAL);
        texts.setLayoutParams(new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = new TextView(this);
        t.setText(title);
        t.setTextColor(getColor(R.color.classic_text));
        t.setTextSize(15);
        texts.addView(t);
        if (summary != null && !summary.isEmpty()) {
            TextView s = new TextView(this);
            s.setText(summary);
            s.setTextColor(getColor(R.color.classic_muted));
            s.setTextSize(12.5f);
            texts.addView(s);
        }
        CheckBox box = new CheckBox(this);
        box.setChecked(value);
        box.setOnCheckedChangeListener((b, on) -> {
            if (suppressSwitch) return;
            if (allow != null && !allow.ok(on)) {
                suppressSwitch = true;
                b.setChecked(!on);
                suppressSwitch = false;
                return;
            }
            settings.raw().edit().putBoolean(key, on).apply();
        });
        row.addView(texts);
        row.addView(box);
        row.setOnClickListener(v -> box.setChecked(!box.isChecked()));
        currentCard.addView(row);
    }

    private void addChoice(String key, String title, String[] options, int selected, IntPick onPick) {
        addDivider();
        View row = inflateAction(title, null, options[clamp(selected, options.length)]);
        TextView valueView = row.findViewById(R.id.tvSettingValue);
        row.setOnClickListener(v -> new AlertDialog.Builder(this)
                .setTitle(title)
                .setSingleChoiceItems(options, clamp(selectedFrom(key, selected), options.length), (d, which) -> {
                    valueView.setText(options[which]);
                    if (onPick != null) onPick.pick(which);
                    d.dismiss();
                })
                .setNegativeButton("Cancel", null)
                .show());
        currentCard.addView(row);
    }

    private void addNumber(String key, String title, String summary, int value, String unit) {
        addDivider();
        String shown = unit == null || unit.isEmpty() ? String.valueOf(value) : value + " " + unit;
        View row = inflateAction(title, summary, shown);
        TextView valueView = row.findViewById(R.id.tvSettingValue);
        row.setOnClickListener(v -> {
            EditText input = new EditText(this);
            input.setInputType(InputType.TYPE_CLASS_NUMBER);
            input.setText(String.valueOf(settings.raw().getInt(key, value)));
            input.setSelection(input.getText().length());
            int pad = dp(20);
            input.setPadding(pad, dp(16), pad, dp(8));
            new AlertDialog.Builder(this)
                    .setTitle(title)
                    .setView(input)
                    .setNegativeButton("Cancel", null)
                    .setPositiveButton("Save", (d, w) -> {
                        try {
                            int n = Integer.parseInt(input.getText().toString().trim());
                            settings.raw().edit().putInt(key, n).apply();
                            valueView.setText(unit == null || unit.isEmpty() ? String.valueOf(n) : n + " " + unit);
                        } catch (NumberFormatException e) {
                            Toast.makeText(this, "Enter a number", Toast.LENGTH_SHORT).show();
                        }
                    })
                    .show();
        });
        currentCard.addView(row);
    }

    private void addText(String key, String title, String hint, String value) {
        addDivider();
        View row = inflateAction(title, hint, value == null || value.isEmpty() ? "—" : value);
        TextView valueView = row.findViewById(R.id.tvSettingValue);
        row.setOnClickListener(v -> {
            EditText input = new EditText(this);
            input.setInputType(InputType.TYPE_CLASS_TEXT);
            input.setHint(hint);
            input.setText(settings.raw().getString(key, value));
            input.setSelection(input.getText().length());
            int pad = dp(20);
            input.setPadding(pad, dp(16), pad, dp(8));
            new AlertDialog.Builder(this)
                    .setTitle(title)
                    .setView(input)
                    .setNegativeButton("Cancel", null)
                    .setPositiveButton("Save", (d, w) -> {
                        String t = input.getText().toString().trim();
                        settings.raw().edit().putString(key, t).apply();
                        valueView.setText(t.isEmpty() ? "—" : t);
                    })
                    .show();
        });
        currentCard.addView(row);
    }

    private void addSeek(String key, String title, String summary, int from, int to, int value, SeekFormat format) {
        addDivider();
        View row = getLayoutInflater().inflate(R.layout.item_setting_seek, currentCard, false);
        ((TextView) row.findViewById(R.id.tvSettingTitle)).setText(title);
        TextView sum = row.findViewById(R.id.tvSettingSummary);
        int clamped = Math.max(from, Math.min(to, value));
        sum.setText(format.label(clamped) + (summary == null || summary.isEmpty() ? "" : " · " + summary));
        SeekBar bar = row.findViewById(R.id.sbSetting);
        bar.setMax(to - from);
        bar.setProgress(clamped - from);
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onProgressChanged(SeekBar seekBar, int progress, boolean fromUser) {
                int v = from + progress;
                sum.setText(format.label(v) + (summary == null || summary.isEmpty() ? "" : " · " + summary));
                if (fromUser) settings.raw().edit().putInt(key, v).apply();
            }
            @Override public void onStartTrackingTouch(SeekBar seekBar) {}
            @Override public void onStopTrackingTouch(SeekBar seekBar) {}
        });
        currentCard.addView(row);
    }

    private void addAction(String title, String summary, String value, Runnable onClick) {
        addDivider();
        View row = inflateAction(title, summary, value);
        if (onClick != null) row.setOnClickListener(v -> onClick.run());
        else row.findViewById(R.id.ivSettingChevron).setVisibility(View.INVISIBLE);
        currentCard.addView(row);
    }

    private View inflateAction(String title, String summary, String value) {
        View row = getLayoutInflater().inflate(R.layout.item_setting_action, currentCard, false);
        ((TextView) row.findViewById(R.id.tvSettingTitle)).setText(title);
        TextView sum = row.findViewById(R.id.tvSettingSummary);
        if (summary == null || summary.isEmpty()) sum.setVisibility(View.GONE);
        else sum.setText(summary);
        TextView val = row.findViewById(R.id.tvSettingValue);
        if (value == null || value.isEmpty()) val.setVisibility(View.GONE);
        else val.setText(value);
        return row;
    }

    private void addDivider() {
        if (currentCard == null || currentCard.getChildCount() == 0) return;
        currentCard.addView(divider());
    }

    private View divider() {
        View d = new View(this);
        d.setBackgroundColor(getColor(R.color.idm_divider));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        lp.setMarginStart(dp(16));
        d.setLayoutParams(lp);
        return d;
    }

    private int selectedFrom(String key, int fallback) {
        return settings.raw().getInt(key, fallback);
    }

    private static int clamp(int v, int len) {
        if (len <= 0) return 0;
        if (v < 0) return 0;
        if (v >= len) return len - 1;
        return v;
    }

    @Override
    protected void onPause() {
        super.onPause();
        TorrentEngine.get().configure(settings);
        App.applySpeedLimit(settings);
        SchedulerReceiver.schedule(this);
        RssReceiver.schedule(this);
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private interface AllowChange {
        boolean ok(boolean on);
    }

    private interface IntPick {
        void pick(int value);
    }

    private interface SeekFormat {
        String label(int value);
    }
}
