package com.nishanth_kj.internetdownloader;

import android.content.ClipboardManager;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.inputmethod.EditorInfo;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.DownloadListener;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.PopupMenu;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.widget.Toast;
import androidx.activity.OnBackPressedCallback;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.content.FileProvider;
import androidx.core.view.GravityCompat;
import androidx.drawerlayout.widget.DrawerLayout;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;
import com.google.android.material.dialog.MaterialAlertDialogBuilder;
import com.google.android.material.floatingactionbutton.FloatingActionButton;
import com.google.android.material.slider.Slider;
import com.google.android.material.tabs.TabLayout;
import com.google.android.material.textfield.TextInputEditText;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URLDecoder;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public class MainActivity extends AppCompatActivity implements DownloadAdapter.OnDownloadActionListener {

    static {
        System.loadLibrary("internetdownloader");
    }

    public native String stringFromJNI();
    public native int nativeStartDownload(String url, String destination, int threads);
    public native void nativePauseDownload(int id);
    public native void nativeResumeDownload(int id);
    public native void nativeCancelDownload(int id);
    public native void nativePauseAll();
    public native void nativeResumeAll();
    public native String nativeGetDownloadProgress(int id);
    public native String nativeGetAllDownloads();
    public native void nativeRestartDownload(int id);
    public native void nativeRemoveDownload(int id, boolean deleteFile);

    private DrawerLayout drawerLayout;
    private RecyclerView rvDownloads;
    private DownloadAdapter adapter;
    private LinearLayout layoutEmpty;
    private View appBarContainer;
    private LinearLayout browserPane;
    private TabLayout tabLayout;
    private View searchBar;
    private EditText etSearchQuery;
    private View filterBanner;
    private TextView tvFilterBanner;
    private TextView tvToolbarSubtitle;
    private TextView tvDrawerStats;
    private View fabScrim;
    private View fabMenuItems;
    private View fabSpeedDialContainer;
    private FloatingActionButton fabMainAdd;
    private FloatingActionButton fabSwitchBrowser;
    private boolean fabExpanded = false;
    private boolean updatingTabProgrammatically = false;
    private WebView webView;
    private EditText etBrowserUrl;
    private ProgressBar browserProgress;
    private ValueCallback<Uri[]> fileChooserCallback;
    private int selectedFilter = 0;
    private int sortMode = 0; // 0=default, 1=name, 2=size, 3=progress
    private String searchQuery = "";
    private boolean browserVisible = false;
    private View[] navCategoryRows;
    private TextView[] navCategoryCounts;
    private DownloadStore store;
    private boolean restoring;
    private final ActivityResultLauncher<String[]> torrentPicker =
            registerForActivityResult(new ActivityResultContracts.OpenDocument(), this::onTorrentPicked);
    private final ActivityResultLauncher<String> backupSaver =
            registerForActivityResult(new ActivityResultContracts.CreateDocument("application/json"), this::writeBackup);
    private final ActivityResultLauncher<String[]> backupPicker =
            registerForActivityResult(new ActivityResultContracts.OpenDocument(), this::readBackup);
    private final ActivityResultLauncher<String[]> linksPicker =
            registerForActivityResult(new ActivityResultContracts.OpenDocument(), this::importLinksFile);
    private final ActivityResultLauncher<String[]> fileChooserLauncher =
            registerForActivityResult(new ActivityResultContracts.OpenMultipleDocuments(), uris -> {
                if (fileChooserCallback == null) return;
                fileChooserCallback.onReceiveValue(uris == null ? null : uris.toArray(new Uri[0]));
                fileChooserCallback = null;
            });

    private final Handler updateHandler = new Handler(Looper.getMainLooper());
    private final Runnable updateRunnable = new Runnable() {
        @Override
        public void run() {
            refreshDownloads();
            updateHandler.postDelayed(this, 500);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(R.layout.activity_main);

        drawerLayout = findViewById(R.id.drawerLayout);
        rvDownloads = findViewById(R.id.rvDownloads);
        layoutEmpty = findViewById(R.id.layoutEmpty);
        browserPane = findViewById(R.id.browserPane);
        appBarContainer = findViewById(R.id.appBarContainer);
        tabLayout = findViewById(R.id.tabLayout);
        searchBar = findViewById(R.id.searchBar);
        etSearchQuery = findViewById(R.id.etSearchQuery);
        filterBanner = findViewById(R.id.filterBanner);
        tvFilterBanner = findViewById(R.id.tvFilterBanner);
        tvToolbarSubtitle = findViewById(R.id.tvToolbarSubtitle);
        tvDrawerStats = findViewById(R.id.tvDrawerStats);
        fabScrim = findViewById(R.id.fabScrim);
        fabMenuItems = findViewById(R.id.fabMenuItems);
        fabSpeedDialContainer = findViewById(R.id.fabSpeedDialContainer);
        fabMainAdd = findViewById(R.id.fabMainAdd);
        fabSwitchBrowser = findViewById(R.id.fabSwitchBrowser);
        webView = findViewById(R.id.webView);
        etBrowserUrl = findViewById(R.id.etBrowserUrl);
        browserProgress = findViewById(R.id.browserProgress);

        adapter = new DownloadAdapter(this);
        rvDownloads.setLayoutManager(new LinearLayoutManager(this));
        rvDownloads.setAdapter(adapter);

        store = new DownloadStore(this);
        DownloadService.ensureRunning(this);
        TorrentEngine.get().start();

        // Top toolbar actions + left drawer toggle
        findViewById(R.id.btnOpenMenu).setOnClickListener(v -> {
            toggleFabMenu(false);
            drawerLayout.openDrawer(GravityCompat.START);
        });
        findViewById(R.id.btnSearchToggle).setOnClickListener(v -> toggleSearchBar());
        findViewById(R.id.btnSearchClear).setOnClickListener(v -> {
            etSearchQuery.setText("");
            toggleSearchBar(false);
        });
        etSearchQuery.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                searchQuery = s == null ? "" : s.toString().trim().toLowerCase(Locale.US);
                if (browserVisible && webView != null) {
                    if (searchQuery.isEmpty()) webView.clearMatches();
                    else webView.findAllAsync(searchQuery);
                    return;
                }
                refreshDownloads();
            }
        });
        findViewById(R.id.btnSortMenu).setOnClickListener(this::showSortMenu);
        findViewById(R.id.btnToolbarBrowser).setOnClickListener(v -> {
            if (browserVisible) showDownloadsTab();
            else showBrowserTab();
        });
        findViewById(R.id.btnToolbarMore).setOnClickListener(this::showToolbarMoreMenu);
        findViewById(R.id.btnClearFilter).setOnClickListener(v -> selectCategoryFilter(0));
        findViewById(R.id.btnEmptyAdd).setOnClickListener(v -> showAddDownloadDialog());
        findViewById(R.id.btnEmptyBrowser).setOnClickListener(v -> showBrowserTab());

        // 1DM tabs: All / Downloading / Finished (Torrents stays in the drawer)
        String[] tabTitles = {"All", "Downloading", "Finished"};
        for (int i = 0; i < tabTitles.length; i++) {
            TabLayout.Tab tab = tabLayout.newTab().setText(tabTitles[i]).setTag(i);
            tabLayout.addTab(tab);
        }
        tabLayout.addOnTabSelectedListener(new TabLayout.OnTabSelectedListener() {
            @Override
            public void onTabSelected(TabLayout.Tab tab) {
                if (updatingTabProgrammatically || tab.getTag() == null) return;
                int filter = (Integer) tab.getTag();
                selectCategoryFilter(filter);
            }
            @Override public void onTabUnselected(TabLayout.Tab tab) {}
            @Override
            public void onTabReselected(TabLayout.Tab tab) {
                if (browserVisible) showDownloadsTab();
            }
        });

        // 1DM-style expandable speed-dial FABs & left Browser switch FAB
        fabSwitchBrowser.setOnClickListener(v -> showBrowserTab());
        fabScrim.setOnClickListener(v -> toggleFabMenu(false));
        fabMainAdd.setOnClickListener(v -> toggleFabMenu(!fabExpanded));
        View.OnClickListener addLinkAction = v -> { toggleFabMenu(false); showAddDownloadDialog(); };
        View.OnClickListener clipAction = v -> { toggleFabMenu(false); addFromClipboard(); };
        View.OnClickListener torrentAction = v -> { toggleFabMenu(false); showAddTorrentDialog(); };
        View.OnClickListener importLinksAction = v -> {
            toggleFabMenu(false);
            linksPicker.launch(new String[]{"text/plain", "text/*", "*/*"});
        };
        findViewById(R.id.fabAddLink).setOnClickListener(addLinkAction);
        findViewById(R.id.fabRowAddLink).setOnClickListener(addLinkAction);
        findViewById(R.id.fabClipboard).setOnClickListener(clipAction);
        findViewById(R.id.fabRowClipboard).setOnClickListener(clipAction);
        findViewById(R.id.fabAddTorrent).setOnClickListener(torrentAction);
        findViewById(R.id.fabRowAddTorrent).setOnClickListener(torrentAction);
        findViewById(R.id.fabPauseAll).setOnClickListener(importLinksAction);
        findViewById(R.id.fabRowPauseResumeAll).setOnClickListener(importLinksAction);

        // Left navigation drawer header + category filters
        findViewById(R.id.btnDrawerSettings).setOnClickListener(v -> {
            closeMenu();
            startActivity(new Intent(this, SettingsActivity.class));
        });
        findViewById(R.id.btnDrawerResetFilter).setOnClickListener(v -> {
            closeMenu();
            selectCategoryFilter(0);
        });
        navCategoryRows = new View[]{
                findViewById(R.id.navCatAll),
                findViewById(R.id.navCatActive),
                findViewById(R.id.navCatCompleted),
                findViewById(R.id.navCatTorrents),
                findViewById(R.id.navCatVideos),
                findViewById(R.id.navCatCompressed),
                findViewById(R.id.navCatPrograms),
                findViewById(R.id.navCatDocuments),
                findViewById(R.id.navCatMusic),
                findViewById(R.id.navCatImages)
        };
        navCategoryCounts = new TextView[]{
                findViewById(R.id.tvCountAll),
                findViewById(R.id.tvCountActive),
                findViewById(R.id.tvCountCompleted),
                findViewById(R.id.tvCountTorrents),
                findViewById(R.id.tvCountVideos),
                findViewById(R.id.tvCountCompressed),
                findViewById(R.id.tvCountPrograms),
                findViewById(R.id.tvCountDocuments),
                findViewById(R.id.tvCountMusic),
                findViewById(R.id.tvCountImages)
        };
        for (int i = 0; i < navCategoryRows.length; i++) {
            final int filterIdx = i;
            if (navCategoryRows[i] != null) {
                navCategoryRows[i].setOnClickListener(v -> {
                    closeMenu();
                    selectCategoryFilter(filterIdx);
                });
            }
        }
        updateDrawerCategoryHighlights();

        findViewById(R.id.navBrowser).setOnClickListener(v -> { closeMenu(); showBrowserTab(); });
        findViewById(R.id.navOpenFolder).setOnClickListener(v -> { closeMenu(); openDownloadsFolder(); });
        findViewById(R.id.navPauseAll).setOnClickListener(v -> {
            closeMenu();
            nativePauseAll();
            TorrentEngine.get().pauseAll();
            refreshDownloads();
        });
        findViewById(R.id.navResumeAll).setOnClickListener(v -> {
            closeMenu();
            nativeResumeAll();
            TorrentEngine.get().resumeAll();
            refreshDownloads();
        });
        findViewById(R.id.navClearCompleted).setOnClickListener(v -> { closeMenu(); clearCompleted(); });
        findViewById(R.id.navExportLinks).setOnClickListener(v -> { closeMenu(); exportLinks(); });
        findViewById(R.id.navAbout).setOnClickListener(v -> { closeMenu(); showAbout(); });
        findViewById(R.id.navBackup).setOnClickListener(v -> {
            closeMenu();
            backupSaver.launch("1idm-backup.json");
        });
        findViewById(R.id.navRestore).setOnClickListener(v -> {
            closeMenu();
            backupPicker.launch(new String[]{"application/json", "text/plain", "*/*"});
        });
        findViewById(R.id.navSettings).setOnClickListener(v -> {
            closeMenu();
            startActivity(new Intent(this, SettingsActivity.class));
        });
        findViewById(R.id.navBottomAdd).setOnClickListener(v -> {
            closeMenu();
            showAddDownloadDialog();
        });

        findViewById(R.id.btnBrowserBack).setOnClickListener(v -> {
            if (webView.canGoBack()) webView.goBack();
        });
        findViewById(R.id.btnBrowserForward).setOnClickListener(v -> {
            if (webView.canGoForward()) webView.goForward();
        });
        findViewById(R.id.btnBrowserGo).setOnClickListener(v -> goBrowser());
        findViewById(R.id.btnBrowserHome).setOnClickListener(v -> webView.loadUrl(new AppSettings(this).browserHome()));
        findViewById(R.id.btnBrowserRefresh).setOnClickListener(v -> {
            if (webView.getProgress() < 100) webView.stopLoading();
            else webView.reload();
        });
        findViewById(R.id.btnBrowserGrab).setOnClickListener(v -> grabLinksOnPage());
        findViewById(R.id.btnBrowserMenu).setOnClickListener(this::showBrowserMenu);
        findViewById(R.id.btnBrowserDownloads).setOnClickListener(v -> showDownloadsTab());
        etBrowserUrl.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId == EditorInfo.IME_ACTION_GO || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER)) {
                goBrowser();
                return true;
            }
            return false;
        });

        setupWebView(webView);
        tabs.add(webView);
        findViewById(R.id.btnBrowserTabs).setOnClickListener(v -> showTabs());
        SchedulerReceiver.schedule(this);
        RssReceiver.schedule(this);

        getOnBackPressedDispatcher().addCallback(this, new OnBackPressedCallback(true) {
            @Override
            public void handleOnBackPressed() {
                if (drawerLayout.isDrawerOpen(GravityCompat.START)) {
                    drawerLayout.closeDrawer(GravityCompat.START);
                } else if (fabExpanded) {
                    toggleFabMenu(false);
                } else if (browserVisible && webView.canGoBack()) {
                    webView.goBack();
                } else if (browserVisible) {
                    showDownloadsTab();
                } else {
                    setEnabled(false);
                    getOnBackPressedDispatcher().onBackPressed();
                }
            }
        });

        restorePersistedDownloads();
        removeOldFinished();
        handleIncomingIntent(getIntent());
    }

    private void closeMenu() {
        drawerLayout.closeDrawer(GravityCompat.START);
    }

    private void selectCategoryFilter(int filter) {
        selectedFilter = filter;
        if (browserVisible) showDownloadsTab();
        if (filter >= 0 && filter <= 3 && tabLayout != null && tabLayout.getTabCount() > filter) {
            updatingTabProgrammatically = true;
            TabLayout.Tab target = tabLayout.getTabAt(filter);
            if (target != null && !target.isSelected()) target.select();
            updatingTabProgrammatically = false;
        }
        String label = filterLabel(filter);
        if (filter >= 4) {
            filterBanner.setVisibility(View.VISIBLE);
            tvFilterBanner.setText("Category: " + label);
        } else {
            filterBanner.setVisibility(View.GONE);
        }
        updateDrawerCategoryHighlights();
        refreshDownloads();
    }

    private void updateDrawerCategoryHighlights() {
        if (navCategoryRows == null) return;
        for (int i = 0; i < navCategoryRows.length; i++) {
            View row = navCategoryRows[i];
            if (row == null) continue;
            if (i == selectedFilter) {
                row.setBackgroundColor(getColor(R.color.idm_drawer_selected));
            } else {
                android.util.TypedValue tv = new android.util.TypedValue();
                getTheme().resolveAttribute(android.R.attr.selectableItemBackground, tv, true);
                row.setBackgroundResource(tv.resourceId);
            }
        }
    }

    private String filterLabel(int filter) {
        switch (filter) {
            case 1: return "Downloading";
            case 2: return "Finished";
            case 3: return "Torrents";
            case 4: return "Videos";
            case 5: return "Compressed";
            case 6: return "Programs & APKs";
            case 7: return "Documents";
            case 8: return "Music & Audio";
            case 9: return "Images";
            default: return "All";
        }
    }

    private void toggleSearchBar() {
        toggleSearchBar(searchBar.getVisibility() != View.VISIBLE);
    }

    private void toggleSearchBar(boolean show) {
        searchBar.setVisibility(show ? View.VISIBLE : View.GONE);
        if (!show) {
            searchQuery = "";
            if (etSearchQuery != null && etSearchQuery.getText().length() > 0) etSearchQuery.setText("");
            refreshDownloads();
        } else {
            etSearchQuery.requestFocus();
        }
    }

    private void toggleFabMenu(boolean expand) {
        fabExpanded = expand;
        if (fabMenuItems != null) fabMenuItems.setVisibility(expand ? View.VISIBLE : View.GONE);
        if (fabScrim != null) fabScrim.setVisibility(expand ? View.VISIBLE : View.GONE);
        if (fabMainAdd != null) fabMainAdd.animate().rotation(expand ? 45f : 0f).setDuration(150).start();
    }

    private void addFromClipboard() {
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        String link = null;
        if (cm != null && cm.hasPrimaryClip() && cm.getPrimaryClip() != null && cm.getPrimaryClip().getItemCount() > 0) {
            CharSequence text = cm.getPrimaryClip().getItemAt(0).getText();
            link = firstLink(text == null ? null : text.toString());
        }
        if (link != null) {
            startDownloadFromUrl(link);
        } else {
            Toast.makeText(this, "No link found in clipboard — paste manually", Toast.LENGTH_SHORT).show();
            showAddDownloadDialog();
        }
    }

    private void togglePauseResumeAll() {
        String[] choices = {"Pause all downloads", "Resume all downloads"};
        new MaterialAlertDialogBuilder(this)
                .setTitle("Queue action")
                .setItems(choices, (d, which) -> {
                    if (which == 0) {
                        nativePauseAll();
                        TorrentEngine.get().pauseAll();
                    } else {
                        nativeResumeAll();
                        TorrentEngine.get().resumeAll();
                    }
                    refreshDownloads();
                })
                .show();
    }

    private void showSortMenu(View anchor) {
        PopupMenu popup = new PopupMenu(this, anchor);
        popup.getMenu().add(0, 0, 0, "Default order");
        popup.getMenu().add(0, 1, 1, "Name (A–Z)");
        popup.getMenu().add(0, 2, 2, "Size (Largest first)");
        popup.getMenu().add(0, 3, 3, "Progress (%)");
        popup.setOnMenuItemClickListener(item -> {
            sortMode = item.getItemId();
            refreshDownloads();
            return true;
        });
        popup.show();
    }

    private void showToolbarMoreMenu(View anchor) {
        PopupMenu popup = new PopupMenu(this, anchor);
        popup.getMenu().add(0, 1, 0, "Add Torrent / Magnet");
        popup.getMenu().add(0, 11, 1, "Link Grabber");
        popup.getMenu().add(0, 12, 2, "Import from text file");
        popup.getMenu().add(0, 10, 3, "Sort");
        popup.getMenu().add(0, 2, 4, "Pause All");
        popup.getMenu().add(0, 3, 5, "Resume All");
        popup.getMenu().add(0, 4, 6, "Clear Finished");
        popup.getMenu().add(0, 5, 7, "Export Links");
        popup.getMenu().add(0, 6, 8, "Backup Data");
        popup.getMenu().add(0, 7, 9, "Restore Backup");
        popup.getMenu().add(0, 13, 10, "Statistics");
        popup.getMenu().add(0, 8, 11, "Settings");
        popup.getMenu().add(0, 9, 12, "About");
        popup.setOnMenuItemClickListener(mi -> {
            switch (mi.getItemId()) {
                case 1: showAddTorrentDialog(); return true;
                case 11: showLinkGrabberDialog(""); return true;
                case 12: linksPicker.launch(new String[]{"text/plain", "text/*", "*/*"}); return true;
                case 10: showSortMenu(anchor); return true;
                case 2: nativePauseAll(); TorrentEngine.get().pauseAll(); refreshDownloads(); return true;
                case 3: nativeResumeAll(); TorrentEngine.get().resumeAll(); refreshDownloads(); return true;
                case 4: clearCompleted(); return true;
                case 5: exportLinks(); return true;
                case 6: backupSaver.launch("1idm-backup.json"); return true;
                case 7: backupPicker.launch(new String[]{"application/json", "text/plain", "*/*"}); return true;
                case 13: showStatistics(); return true;
                case 8: startActivity(new Intent(this, SettingsActivity.class)); return true;
                case 9: showAbout(); return true;
                default: return false;
            }
        });
        popup.show();
    }

    private void showDownloadsTab() {
        browserVisible = false;
        toggleFabMenu(false);
        browserPane.setVisibility(View.GONE);
        rvDownloads.setVisibility(View.VISIBLE);
        if (appBarContainer != null) appBarContainer.setVisibility(View.VISIBLE);
        if (tabLayout != null) tabLayout.setVisibility(View.VISIBLE);
        if (fabSpeedDialContainer != null) fabSpeedDialContainer.setVisibility(View.VISIBLE);
        if (fabSwitchBrowser != null) fabSwitchBrowser.setVisibility(View.VISIBLE);
        if (selectedFilter >= 4 && filterBanner != null) filterBanner.setVisibility(View.VISIBLE);
        drawerLayout.setDrawerLockMode(DrawerLayout.LOCK_MODE_UNLOCKED);
        refreshDownloads();
    }

    private void showBrowserTab() {
        browserVisible = true;
        toggleFabMenu(false);
        if (searchBar != null) searchBar.setVisibility(View.GONE);
        if (appBarContainer != null) appBarContainer.setVisibility(View.GONE);
        browserPane.setVisibility(View.VISIBLE);
        rvDownloads.setVisibility(View.GONE);
        layoutEmpty.setVisibility(View.GONE);
        if (filterBanner != null) filterBanner.setVisibility(View.GONE);
        if (tabLayout != null) tabLayout.setVisibility(View.GONE);
        if (fabSpeedDialContainer != null) fabSpeedDialContainer.setVisibility(View.GONE);
        if (fabSwitchBrowser != null) fabSwitchBrowser.setVisibility(View.GONE);
        drawerLayout.setDrawerLockMode(DrawerLayout.LOCK_MODE_LOCKED_CLOSED);
        String current = webView.getUrl();
        if (current == null || current.isEmpty() || "about:blank".equals(current) || "https://".equals(current)) {
            webView.loadUrl(new AppSettings(this).browserHome());
        }
        applyBrowserSettings();
        updateMediaButton();
        updateTabsButton();
    }

    /** Media the current page loaded (url -> kind), newest last. Cleared on navigation. */
    private final LinkedHashMap<String, String> pageMedia = new LinkedHashMap<>();
    private String defaultUserAgent;

    private void applyBrowserSettings() {
        if (defaultUserAgent == null) defaultUserAgent = webView.getSettings().getUserAgentString();
        boolean desktop = new AppSettings(this).desktopSite();
        String ua = desktop ? BrowserGuard.DESKTOP_UA : defaultUserAgent;
        if (!ua.equals(webView.getSettings().getUserAgentString())) {
            webView.getSettings().setUserAgentString(ua);
            webView.getSettings().setUseWideViewPort(desktop);
            webView.getSettings().setLoadWithOverviewMode(desktop);
            if (webView.getUrl() != null) webView.reload();
        }
    }

    private void updateMediaButton() {
        Button b = findViewById(R.id.btnBrowserMedia);
        if (b == null) return;
        int n;
        synchronized (pageMedia) {
            n = pageMedia.size();
        }
        b.setEnabled(n > 0);
        b.setText(n > 0 ? "Media (" + n + ")" : "Media");
    }

    /** Lists media the page loaded (files and HLS/DASH streams). */
    private void showPageMedia() {
        final List<String> urls = new ArrayList<>();
        final List<String> labels = new ArrayList<>();
        synchronized (pageMedia) {
            for (Map.Entry<String, String> e : pageMedia.entrySet()) {
                urls.add(e.getKey());
                String name = URLUtil.guessFileName(e.getKey(), null, null);
                labels.add(("stream".equals(e.getValue()) ? "[stream] " : "[" + e.getValue() + "] ") + name);
            }
        }
        if (urls.isEmpty()) return;
        new MaterialAlertDialogBuilder(this)
                .setTitle("Media on this page")
                .setItems(labels.toArray(new String[0]), (d, which) -> {
                    startDownloadFromUrl(urls.get(which));
                })
                .setNegativeButton("Close", null)
                .show();
    }

    private void copyToClipboard(String text) {
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (cm != null) cm.setPrimaryClip(ClipData.newPlainText("link", text));
        Toast.makeText(this, "Copied", Toast.LENGTH_SHORT).show();
    }

    private void showBrowserMenu(View anchor) {
        PopupMenu popup = new PopupMenu(this, anchor);
        popup.getMenu().add(0, 1, 0, "New tab");
        popup.getMenu().add(0, 2, 1, "New private tab");
        popup.getMenu().add(0, 3, 2, "Bookmark this page");
        popup.getMenu().add(0, 4, 3, "Bookmarks");
        popup.getMenu().add(0, 5, 4, "History");
        popup.getMenu().add(0, 6, 5, "Grab all links");
        popup.getMenu().add(0, 7, 6, "Download this page");
        popup.getMenu().add(0, 8, 7, "Add to home screen");
        popup.getMenu().add(0, 9, 8, new AppSettings(this).desktopSite() ? "Mobile site" : "Desktop site");
        popup.getMenu().add(0, 10, 9, "Close tab");
        popup.setOnMenuItemClickListener(mi -> {
            switch (mi.getItemId()) {
                case 1: newTab(false); return true;
                case 2: newTab(true); return true;
                case 3: addBookmark(); return true;
                case 4: showBookmarks(); return true;
                case 5: showHistory(); return true;
                case 6: grabLinksOnPage(); return true;
                case 7:
                    if (webView.getUrl() != null) startDownloadFromUrl(webView.getUrl());
                    return true;
                case 8: addHomeShortcut(); return true;
                case 9: {
                    AppSettings st = new AppSettings(this);
                    st.raw().edit().putBoolean(AppSettings.DESKTOP_SITE, !st.desktopSite()).apply();
                    applyBrowserSettings();
                    return true;
                }
                case 10: closeTab(webView); return true;
                default: return false;
            }
        });
        popup.show();
    }

    /** Collects http(s) and magnet links from the current page (desktop Link Grabber). */
    private void grabLinksOnPage() {
        if (webView == null) {
            showLinkGrabberDialog("");
            return;
        }
        webView.evaluateJavascript(
                "(function(){var s=[];function a(u){if(u&&s.indexOf(u)<0)s.push(u);}"
                        + "document.querySelectorAll('a[href]').forEach(function(el){a(el.href);});"
                        + "document.querySelectorAll('video,audio,source,img').forEach(function(el){a(el.currentSrc||el.src);});"
                        + "return s.join('\\n');})()",
                value -> {
                    String raw = value == null ? "" : value;
                    if (raw.length() >= 2 && raw.charAt(0) == '"') {
                        try {
                            raw = new JSONObject("{\"v\":" + raw + "}").getString("v");
                        } catch (JSONException ignored) {
                            raw = raw.replace("\\n", "\n").replace("\\\"", "\"");
                            if (raw.startsWith("\"") && raw.endsWith("\"")) {
                                raw = raw.substring(1, raw.length() - 1);
                            }
                        }
                    }
                    showLinkGrabberDialog(raw);
                });
    }

    private void showLinkGrabberDialog(String seed) {
        EditText box = new EditText(this);
        box.setHint("Paste links, one per line");
        box.setMinLines(6);
        box.setGravity(android.view.Gravity.TOP);
        box.setInputType(android.text.InputType.TYPE_CLASS_TEXT | android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        if (seed != null && !seed.isEmpty() && !"null".equals(seed)) box.setText(seed);
        int pad = (int) (16 * getResources().getDisplayMetrics().density);
        box.setPadding(pad, pad, pad, pad);
        new MaterialAlertDialogBuilder(this)
                .setTitle("Link Grabber")
                .setView(box)
                .setPositiveButton("Download all", (d, w) -> {
                    List<String> urls = allLinks(box.getText() == null ? "" : box.getText().toString());
                    if (urls.isEmpty()) {
                        Toast.makeText(this, "No links found", Toast.LENGTH_SHORT).show();
                        return;
                    }
                    for (String u : urls) startDownloadFromUrl(u);
                    Toast.makeText(this, urls.size() + " download" + (urls.size() == 1 ? "" : "s") + " added", Toast.LENGTH_SHORT).show();
                    showDownloadsTab();
                })
                .setNeutralButton("From file", (d, w) -> linksPicker.launch(new String[]{"text/plain", "text/*", "*/*"}))
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void showHistory() {
        JSONArray all = new AppSettings(this).history();
        if (all.length() == 0) {
            Toast.makeText(this, "No history yet", Toast.LENGTH_SHORT).show();
            return;
        }
        String[] titles = new String[all.length()];
        for (int i = 0; i < all.length(); i++) {
            JSONObject row = all.optJSONObject(i);
            titles[i] = row == null ? "" : row.optString("title", row.optString("url"));
        }
        new MaterialAlertDialogBuilder(this)
                .setTitle("History")
                .setItems(titles, (d, which) -> {
                    JSONObject row = all.optJSONObject(which);
                    if (row != null) {
                        showBrowserTab();
                        webView.loadUrl(row.optString("url"));
                    }
                })
                .setNeutralButton("Clear", (d, w) -> {
                    new AppSettings(this).raw().edit().putString(AppSettings.HISTORY, "[]").apply();
                    Toast.makeText(this, "History cleared", Toast.LENGTH_SHORT).show();
                })
                .setNegativeButton("Close", null)
                .show();
    }

    private void importLinksFile(Uri uri) {
        if (uri == null) return;
        List<String> urls = new ArrayList<>();
        try (InputStream in = getContentResolver().openInputStream(uri);
             BufferedReader reader = new BufferedReader(new InputStreamReader(in, "UTF-8"))) {
            if (in == null) {
                Toast.makeText(this, "Could not read the file", Toast.LENGTH_LONG).show();
                return;
            }
            String line;
            while ((line = reader.readLine()) != null) {
                for (String u : allLinks(line)) {
                    if (!urls.contains(u)) urls.add(u);
                }
            }
        } catch (Exception e) {
            Toast.makeText(this, "Could not read the file", Toast.LENGTH_LONG).show();
            return;
        }
        if (urls.isEmpty()) {
            Toast.makeText(this, "No links in that file", Toast.LENGTH_SHORT).show();
            return;
        }
        for (String u : urls) startDownloadFromUrl(u);
        Toast.makeText(this, urls.size() + " download" + (urls.size() == 1 ? "" : "s") + " added", Toast.LENGTH_SHORT).show();
        showDownloadsTab();
    }

    private void showStatistics() {
        int http = 0, torrents = 0, streams = 0, active = 0, finished = 0;
        try {
            JSONArray arr = new JSONArray(nativeGetAllDownloads());
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.optJSONObject(i);
                if (o == null) continue;
                http++;
                String st = o.optString("status");
                if ("downloading".equalsIgnoreCase(st) || "connecting".equalsIgnoreCase(st)) active++;
                if ("completed".equalsIgnoreCase(st) || "finished".equalsIgnoreCase(st)) finished++;
            }
        } catch (Exception ignored) {
            // native list unavailable
        }
        torrents = TorrentEngine.get().snapshots().size();
        streams = HlsEngine.get().snapshots().size();
        new MaterialAlertDialogBuilder(this)
                .setTitle("Statistics")
                .setMessage("HTTP downloads: " + http
                        + "\nTorrents: " + torrents
                        + "\nVideo streams: " + streams
                        + "\nActive: " + active
                        + "\nFinished: " + finished
                        + "\nBookmarks: " + new AppSettings(this).bookmarks().length()
                        + "\nHistory: " + new AppSettings(this).history().length())
                .setPositiveButton("OK", null)
                .show();
    }

    /** Every http(s) or magnet link in text, in order. */
    static List<String> allLinks(String text) {
        List<String> out = new ArrayList<>();
        if (text == null || text.isEmpty()) return out;
        Matcher m = Pattern.compile("(https?://\\S+|magnet:\\?\\S+)", Pattern.CASE_INSENSITIVE).matcher(text);
        while (m.find()) {
            String u = m.group(1).replaceAll("[)\\].,;!?\"']+$", "");
            if (!out.contains(u)) out.add(u);
        }
        return out;
    }

    private void setupWebView(WebView w) {
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setDatabaseEnabled(true);
        s.setLoadWithOverviewMode(true);
        s.setUseWideViewPort(true);
        s.setSupportZoom(true);
        s.setBuiltInZoomControls(true);
        s.setDisplayZoomControls(false);
        s.setMediaPlaybackRequiresUserGesture(true);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);
        if (tabs.isEmpty()) {
            applyBrowserSettings();
            findViewById(R.id.btnBrowserMedia).setOnClickListener(v -> showPageMedia());
        }
        w.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onProgressChanged(WebView view, int newProgress) {
                if (view != webView || browserProgress == null) return;
                if (newProgress >= 100) {
                    browserProgress.setVisibility(View.GONE);
                } else {
                    browserProgress.setVisibility(View.VISIBLE);
                    browserProgress.setProgress(newProgress);
                }
            }

            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> filePathCallback, FileChooserParams fileChooserParams) {
                if (fileChooserCallback != null) fileChooserCallback.onReceiveValue(null);
                fileChooserCallback = filePathCallback;
                String[] types = fileChooserParams != null ? fileChooserParams.getAcceptTypes() : null;
                if (types == null || types.length == 0 || (types.length == 1 && (types[0] == null || types[0].isEmpty()))) {
                    types = new String[]{"*/*"};
                }
                fileChooserLauncher.launch(types);
                return true;
            }
        });
        w.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                Uri uri = request.getUrl();
                if (blockAdsCached && BrowserGuard.isAd(uri)) {
                    return new WebResourceResponse("text/plain", "utf-8", new ByteArrayInputStream(new byte[0]));
                }
                String kind = BrowserGuard.mediaKind(uri, request.getRequestHeaders() == null ? null : request.getRequestHeaders().get("Accept"));
                if (kind != null && !request.isForMainFrame()) {
                    boolean added;
                    synchronized (pageMedia) {
                        added = pageMedia.put(uri.toString(), kind) == null;
                    }
                    if (added) runOnUiThread(MainActivity.this::updateMediaButton);
                }
                return null;
            }

            @Override
            public void onPageStarted(WebView view, String url, Bitmap favicon) {
                if (view == webView) {
                    synchronized (pageMedia) {
                        pageMedia.clear();
                    }
                    blockAdsCached = new AppSettings(MainActivity.this).blockAds();
                    updateMediaButton();
                    if (url != null && etBrowserUrl != null && !etBrowserUrl.hasFocus()) etBrowserUrl.setText(url);
                }
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri uri = request.getUrl();
                String url = uri.toString();
                if (shouldGrabUrl(url)) {
                    startDownloadFromUrl(url);
                    return true;
                }
                return false;
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                if (url != null && view == webView) {
                    if (etBrowserUrl != null && !etBrowserUrl.hasFocus()) etBrowserUrl.setText(url);
                    new AppSettings(MainActivity.this).addHistory(view.getTitle(), url);
                }
            }
        });
        w.setDownloadListener((url, userAgent, contentDisposition, mimeType, contentLength) -> startDownloadFromUrl(url));
        w.setOnLongClickListener(v -> {
            WebView.HitTestResult hit = w.getHitTestResult();
            if (hit == null) return false;
            int type = hit.getType();
            String extra = hit.getExtra();
            if (extra == null || extra.isEmpty()) return false;
            if (type == WebView.HitTestResult.SRC_ANCHOR_TYPE
                    || type == WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE
                    || type == WebView.HitTestResult.IMAGE_TYPE) {
                new MaterialAlertDialogBuilder(this)
                        .setTitle(extra)
                        .setItems(new CharSequence[]{"Download", "Copy link", "Open"}, (d, which) -> {
                            if (which == 0) startDownloadFromUrl(extra);
                            else if (which == 1) copyToClipboard(extra);
                            else w.loadUrl(extra);
                        })
                        .show();
                return true;
            }
            return false;
        });
    }

    /** Open browser pages; `webView` is the one on screen. */
    private final List<WebView> tabs = new ArrayList<>();

    private void showTabs() {
        List<String> labels = new ArrayList<>();
        for (WebView t : tabs) {
            String title = t.getTitle();
            String url = t.getUrl();
            labels.add((t == webView ? "● " : "") + (title != null && !title.isEmpty() ? title : url != null ? url : "New tab"));
        }
        labels.add("+ New tab");
        labels.add("+ New private tab");
        labels.add("★ Bookmark this page");
        labels.add("Bookmarks…");
        labels.add("Add this page to the home screen");
        new MaterialAlertDialogBuilder(this)
                .setTitle("Tabs (" + tabs.size() + ")")
                .setItems(labels.toArray(new String[0]), (dlg, which) -> {
                    int extra = which - tabs.size();
                    if (extra == 0) newTab(false);
                    else if (extra == 1) newTab(true);
                    else if (extra == 2) addBookmark();
                    else if (extra == 3) showBookmarks();
                    else if (extra == 4) addHomeShortcut();
                    else switchTab(tabs.get(which));
                })
                .setNeutralButton("Close this tab", (dlg, w) -> closeTab(webView))
                .setNegativeButton("Cancel", null)
                .show();
    }

    /** Private tabs keep no cache, form data or history and are wiped when closed. */
    private final Set<WebView> privateTabs = new HashSet<>();

    private void newTab(boolean isPrivate) {
        WebView w = new WebView(this);
        setupWebView(w);
        if (isPrivate) {
            privateTabs.add(w);
            w.getSettings().setCacheMode(WebSettings.LOAD_NO_CACHE);
            w.getSettings().setSaveFormData(false);
            Toast.makeText(this, "Private tab: nothing is cached or kept after it closes (cookies are shared with other tabs)", Toast.LENGTH_LONG).show();
        }
        w.getSettings().setUserAgentString(webView.getSettings().getUserAgentString());
        tabs.add(w);
        switchTab(w);
        w.loadUrl(new AppSettings(this).browserHome());
        etBrowserUrl.setText(new AppSettings(this).browserHome());
    }

    private void switchTab(WebView w) {
        if (w == webView) return;
        ViewGroup pane = (ViewGroup) webView.getParent();
        ViewGroup.LayoutParams lp = webView.getLayoutParams();
        pane.removeView(webView);
        pane.addView(w, lp);
        webView = w;
        etBrowserUrl.setText(w.getUrl() != null ? w.getUrl() : new AppSettings(this).browserHome());
        synchronized (pageMedia) {
            pageMedia.clear();
        }
        updateMediaButton();
        updateTabsButton();
    }

    private void closeTab(WebView w) {
        if (tabs.size() <= 1) {
            String home = new AppSettings(this).browserHome();
            w.loadUrl(home);
            etBrowserUrl.setText(home);
            return;
        }
        int i = tabs.indexOf(w);
        tabs.remove(w);
        switchTab(tabs.get(Math.max(0, i - 1)));
        if (privateTabs.remove(w)) {
            w.clearHistory();
            w.clearCache(true);
            w.clearFormData();
        }
        w.destroy();
        updateTabsButton();
    }

    private void addBookmark() {
        String url = webView.getUrl();
        if (url == null || !url.startsWith("http")) return;
        try {
            AppSettings s = new AppSettings(this);
            JSONArray all = s.bookmarks();
            String title = webView.getTitle();
            all.put(new JSONObject().put("title", title == null || title.isEmpty() ? url : title).put("url", url));
            s.raw().edit().putString(AppSettings.BOOKMARKS, all.toString()).apply();
            Toast.makeText(this, "Bookmarked", Toast.LENGTH_SHORT).show();
        } catch (JSONException ignored) {
            // nothing saved
        }
    }

    private void showBookmarks() {
        AppSettings s = new AppSettings(this);
        JSONArray all = s.bookmarks();
        if (all.length() == 0) {
            Toast.makeText(this, "No bookmarks yet (Tabs › Bookmark this page)", Toast.LENGTH_LONG).show();
            return;
        }
        String[] titles = new String[all.length()];
        for (int i = 0; i < all.length(); i++) titles[i] = all.optJSONObject(i).optString("title");
        new MaterialAlertDialogBuilder(this)
                .setTitle("Bookmarks")
                .setItems(titles, (dlg, which) -> webView.loadUrl(all.optJSONObject(which).optString("url")))
                .setNeutralButton("Delete…", (dlg, w) -> new MaterialAlertDialogBuilder(this)
                        .setTitle("Delete a bookmark")
                        .setItems(titles, (d2, which) -> {
                            all.remove(which);
                            s.raw().edit().putString(AppSettings.BOOKMARKS, all.toString()).apply();
                        })
                        .show())
                .setNegativeButton("Close", null)
                .show();
    }

    /** Pins the current page to the launcher; it opens in the built-in browser. */
    private void addHomeShortcut() {
        String url = webView.getUrl();
        if (url == null || !url.startsWith("http")) return;
        if (Build.VERSION.SDK_INT < 26) {
            Toast.makeText(this, "Home screen shortcuts need Android 8 or newer", Toast.LENGTH_LONG).show();
            return;
        }
        ShortcutManager sm = getSystemService(ShortcutManager.class);
        if (sm == null || !sm.isRequestPinShortcutSupported()) {
            Toast.makeText(this, "Your launcher doesn't accept shortcuts", Toast.LENGTH_LONG).show();
            return;
        }
        Intent open = new Intent(this, MainActivity.class).setAction(Intent.ACTION_MAIN).putExtra("open_url", url);
        String title = webView.getTitle() == null || webView.getTitle().isEmpty() ? url : webView.getTitle();
        ShortcutInfo info = new ShortcutInfo.Builder(this, "page-" + url.hashCode())
                .setShortLabel(title.length() > 24 ? title.substring(0, 24) : title)
                .setIcon(Icon.createWithResource(this, R.mipmap.ic_launcher))
                .setIntent(open)
                .build();
        sm.requestPinShortcut(info, null);
    }

    /** Shares every download address in the list as text. */
    private void exportLinks() {
        StringBuilder sb = new StringBuilder();
        for (DownloadStore.Record rec : store.loadAll()) sb.append(rec.url).append('\n');
        if (sb.length() == 0) {
            Toast.makeText(this, "The list is empty", Toast.LENGTH_SHORT).show();
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, sb.toString());
        startActivity(Intent.createChooser(send, "Export download links"));
    }

    /** Unpacks a .zip next to it, into a folder with the same name (paths outside it are skipped). */
    private void extractZip(File zip) {
        Toast.makeText(this, "Extracting " + zip.getName() + "…", Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            File dir = new File(zip.getParentFile(), zip.getName().replaceFirst("(?i)\\.zip$", ""));
            int count = 0;
            String error = null;
            try (ZipInputStream in = new ZipInputStream(new FileInputStream(zip))) {
                String root = dir.getCanonicalPath() + File.separator;
                ZipEntry e;
                byte[] buf = new byte[256 * 1024];
                while ((e = in.getNextEntry()) != null) {
                    File out = new File(dir, e.getName());
                    if (!out.getCanonicalPath().startsWith(root)) continue; // "zip slip"
                    if (e.isDirectory()) {
                        //noinspection ResultOfMethodCallIgnored
                        out.mkdirs();
                        continue;
                    }
                    //noinspection ResultOfMethodCallIgnored
                    out.getParentFile().mkdirs();
                    try (OutputStream os = new FileOutputStream(out)) {
                        int n;
                        while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
                    }
                    count++;
                }
            } catch (Exception ex) {
                error = ex.getMessage();
            }
            final String msg = error == null ? "Extracted " + count + " file(s) to " + dir.getName() : "Couldn't extract: " + error;
            runOnUiThread(() -> Toast.makeText(this, msg, Toast.LENGTH_LONG).show());
        }, "unzip").start();
    }

    private void updateTabsButton() {
        Button b = findViewById(R.id.btnBrowserTabs);
        if (b != null) b.setText(String.valueOf(tabs.size()));
    }

    private boolean shouldGrabUrl(String url) {
        if (url == null) return false;
        String lower = url.toLowerCase(Locale.US);
        if (lower.startsWith("magnet:") || lower.startsWith("idr:")) return true;
        return lower.contains(".torrent")
                || lower.endsWith(".zip") || lower.endsWith(".rar") || lower.endsWith(".7z")
                || lower.endsWith(".mp4") || lower.endsWith(".mkv") || lower.endsWith(".iso")
                || lower.endsWith(".exe") || lower.endsWith(".msi") || lower.endsWith(".apk")
                || lower.endsWith(".pdf");
    }

    private void goBrowser() {
        String url = etBrowserUrl.getText() != null ? etBrowserUrl.getText().toString().trim() : "";
        if (url.isEmpty()) {
            webView.loadUrl(new AppSettings(this).browserHome());
            return;
        }
        if (shouldGrabUrl(url) && !url.startsWith("http")) {
            startDownloadFromUrl(url);
            return;
        }
        if (!url.startsWith("http://") && !url.startsWith("https://") && !url.startsWith("magnet:")) {
            if (url.contains(" ") || !url.contains(".")) {
                webView.loadUrl(new AppSettings(this).searchUrl(url));
                return;
            }
            url = "https://" + url;
        }
        if (shouldGrabUrl(url) && (url.toLowerCase(Locale.US).startsWith("magnet:") || looksLikeDirectFile(url))) {
            startDownloadFromUrl(url);
            return;
        }
        webView.loadUrl(url);
    }

    private boolean looksLikeDirectFile(String url) {
        String path = url.toLowerCase(Locale.US);
        int q = path.indexOf('?');
        if (q >= 0) path = path.substring(0, q);
        return path.endsWith(".zip") || path.endsWith(".rar") || path.endsWith(".7z")
                || path.endsWith(".mp4") || path.endsWith(".mkv") || path.endsWith(".iso")
                || path.endsWith(".exe") || path.endsWith(".msi") || path.endsWith(".apk")
                || path.endsWith(".pdf") || path.endsWith(".torrent");
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIncomingIntent(intent);
    }

    // Handles a magnet:/idr: link that launched or was forwarded to this activity
    // (see the intent-filter in AndroidManifest.xml), starting a download without
    // prompting the user for a save path.
    private void handleIncomingIntent(Intent intent) {
        if (intent == null) return;
        String pinned = intent.getStringExtra("open_url");
        if (pinned != null && pinned.startsWith("http")) {
            // A page pinned to the home screen.
            showBrowserTab();
            webView.loadUrl(pinned);
            return;
        }
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            String shared = firstLink(intent.getStringExtra(Intent.EXTRA_TEXT));
            if (shared == null) {
                Toast.makeText(this, "No link found in what was shared", Toast.LENGTH_SHORT).show();
                return;
            }
            startDownloadFromUrl(shared);
            return;
        }
        Uri data = intent.getData();
        if (data == null) return;

        String url = data.toString();
        String scheme = data.getScheme();
        if ("content".equalsIgnoreCase(scheme) || "file".equalsIgnoreCase(scheme)) {
            File local = copyUriToCache(data, "open.torrent");
            if (local != null) startDownloadFromUrl(local.getAbsolutePath(), 1);
            return;
        }
        if (scheme != null && scheme.equalsIgnoreCase("idr")) {
            String encoded = url.length() > 6 ? url.substring(6) : "";
            try {
                url = URLDecoder.decode(encoded, "UTF-8");
            } catch (Exception e) {
                url = encoded;
            }
        }
        if (url.isEmpty()) return;
        startDownloadFromUrl(url);
        Toast.makeText(this, "Download added from link", Toast.LENGTH_SHORT).show();
        refreshDownloads();
    }

    private void startDownloadFromUrl(String url) {
        startDownloadFromUrl(url, new AppSettings(this).connections());
    }

    private void startDownloadFromUrl(String url, int threads) {
        File destFolder = AppSettings.downloadDir(this);
        if (destFolder == null) return;
        AppSettings settings = new AppSettings(this);
        if (settings.wifiOnly() && AppSettings.onMobileData(this)) {
            Toast.makeText(this, "Wi-Fi only is on (Settings): connect to Wi-Fi to download", Toast.LENGTH_LONG).show();
            return;
        }

        if (HlsEngine.isStream(url)) {
            boolean dash = DashManifest.isDash(url);
            String stem = URLUtil.guessFileName(url, null, null);
            int dot = stem.lastIndexOf('.');
            stem = dot > 0 ? stem.substring(0, dot) : stem;
            if (stem.isEmpty() || stem.equalsIgnoreCase("index") || stem.equalsIgnoreCase("master")
                    || stem.equalsIgnoreCase("playlist") || stem.equalsIgnoreCase("manifest")) {
                stem = "video";
            }
            File target = freeName(new File(destFolder, stem + (dash ? ".mp4" : ".ts")));
            HlsEngine.get().add(url, target);
            Toast.makeText(this, "Video stream added", Toast.LENGTH_SHORT).show();
            DownloadService.ensureRunning(this);
            showDownloadsTab();
            refreshDownloads();
            return;
        }
        if (TorrentEngine.isTorrentSource(url)) {
            int id = TorrentEngine.get().add(url, destFolder);
            if (id < 0) {
                Toast.makeText(this, "Could not start torrent", Toast.LENGTH_LONG).show();
                return;
            }
            store.upsert(url, destFolder.getAbsolutePath(), "torrent", threads, true, 1);
            Toast.makeText(this, "Torrent added", Toast.LENGTH_SHORT).show();
        } else {
            String filename = URLUtil.guessFileName(url, null, null);
            if (filename == null || filename.isEmpty()) {
                filename = "download_" + System.currentTimeMillis();
            }
            File target = new File(destFolder, filename);
            if (settings.renameDuplicates()) target = freeName(target);
            filename = target.getName();
            String destPath = target.getAbsolutePath();
            nativeStartDownload(url, destPath, threads);
            store.upsert(url, destPath, filename, threads, false, 1);
            Toast.makeText(this, "Download added", Toast.LENGTH_SHORT).show();
        }
        DownloadService.ensureRunning(this);
        showDownloadsTab();
        refreshDownloads();
    }

    @Override
    protected void onResume() {
        super.onResume();
        updateHandler.post(updateRunnable);
        if (webView != null) applyBrowserSettings();
        blockAdsCached = new AppSettings(this).blockAds();
        // Android only lets the app read the clipboard once it has focus.
        getWindow().getDecorView().post(this::offerCopiedLink);
    }

    private String lastOfferedLink;
    /** Read on the UI thread; shouldInterceptRequest runs on a background thread. */
    private volatile boolean blockAdsCached = true;

    /** Asks to download a link that was copied before opening the app (Settings). */
    private void offerCopiedLink() {
        if (!new AppSettings(this).catchClipboard()) return;
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (cm == null || !cm.hasPrimaryClip() || cm.getPrimaryClip() == null || cm.getPrimaryClip().getItemCount() == 0) return;
        CharSequence text = cm.getPrimaryClip().getItemAt(0).getText();
        String link = firstLink(text == null ? null : text.toString());
        if (link == null || link.equals(lastOfferedLink)) return;
        lastOfferedLink = link;
        new MaterialAlertDialogBuilder(this)
                .setTitle("Download copied link?")
                .setMessage(link)
                .setPositiveButton("Download", (d, w) -> startDownloadFromUrl(link))
                .setNegativeButton("No", null)
                .show();
    }

    /** First http(s) or magnet link in a piece of text, or null. */
    static String firstLink(String text) {
        if (text == null) return null;
        Matcher m = Pattern
                .compile("(https?://\\S+|magnet:\\?\\S+)", Pattern.CASE_INSENSITIVE)
                .matcher(text);
        return m.find() ? m.group(1).replaceAll("[)\\].,;!?\"']+$", "") : null;
    }

    /** "name.ext" -> "name (1).ext" until the file doesn't exist. */
    static File freeName(File f) {
        if (!f.exists()) return f;
        String name = f.getName();
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        String ext = dot > 0 ? name.substring(dot) : "";
        for (int n = 1; n < 10000; n++) {
            File c = new File(f.getParentFile(), stem + " (" + n + ")" + ext);
            if (!c.exists()) return c;
        }
        return f;
    }

    @Override
    protected void onPause() {
        super.onPause();
        updateHandler.removeCallbacks(updateRunnable);
    }

    private boolean matchesCategoryFilter(DownloadItem item, int filter) {
        String fname = item.filename == null ? "" : item.filename.toLowerCase(Locale.US);
        switch (filter) {
            case 1: return item.status == 1 || item.status == 0;
            case 2: return item.status == 3;
            case 3: return item.isTorrent;
            case 4: return fname.endsWith(".mp4") || fname.endsWith(".mkv") || fname.endsWith(".avi")
                    || fname.endsWith(".webm") || fname.endsWith(".mov") || fname.endsWith(".ts");
            case 5: return fname.endsWith(".zip") || fname.endsWith(".rar") || fname.endsWith(".7z")
                    || fname.endsWith(".tar") || fname.endsWith(".gz");
            case 6: return fname.endsWith(".exe") || fname.endsWith(".msi")
                    || fname.endsWith(".apk") || fname.endsWith(".iso");
            case 7: return fname.endsWith(".pdf") || fname.endsWith(".doc") || fname.endsWith(".docx")
                    || fname.endsWith(".txt") || fname.endsWith(".epub");
            case 8: return fname.endsWith(".mp3") || fname.endsWith(".flac") || fname.endsWith(".aac")
                    || fname.endsWith(".ogg") || fname.endsWith(".wav") || fname.endsWith(".m4a");
            case 9: return fname.endsWith(".jpg") || fname.endsWith(".jpeg") || fname.endsWith(".png")
                    || fname.endsWith(".webp") || fname.endsWith(".gif");
            default: return true;
        }
    }

    private void refreshDownloads() {
        try {
            List<DownloadItem> allItems = new ArrayList<>();
            String jsonStr = nativeGetAllDownloads();
            if (jsonStr != null && !jsonStr.isEmpty()) {
                JSONArray arr = new JSONArray(jsonStr);
                for (int i = 0; i < arr.length(); i++) {
                    JSONObject obj = arr.getJSONObject(i);
                    DownloadItem item = new DownloadItem(
                            obj.getInt("id"),
                            obj.getString("filename"),
                            obj.getString("url"),
                            obj.getString("destination"),
                            obj.getLong("downloaded"),
                            obj.getLong("total"),
                            obj.getDouble("speed"),
                            obj.getInt("status"),
                            obj.getInt("threads"),
                            obj.getBoolean("isTorrent")
                    );
                    store.upsert(item.url, item.destination, item.filename, item.threads, item.isTorrent, item.status);
                    allItems.add(item);
                }
            }

            for (TorrentEngine.Snapshot snap : TorrentEngine.get().snapshots()) {
                DownloadItem item = new DownloadItem(
                        snap.id, snap.name, snap.source, snap.saveDir,
                        snap.downloaded, snap.total, snap.speed, snap.status,
                        1, true, snap.peers, snap.seeds);
                store.upsert(item.url, item.destination, item.filename, 1, true, item.status);
                allItems.add(item);
            }

            for (HlsEngine.Snapshot snap : HlsEngine.get().snapshots()) {
                DownloadItem item = new DownloadItem(
                        snap.id, snap.name, snap.url, snap.path,
                        snap.downloaded, snap.total, snap.speed, snap.status,
                        4, false);
                allItems.add(item);
            }

            int[] counts = new int[10];
            int activeCount = 0;
            double totalSpeed = 0;
            List<DownloadItem> list = new ArrayList<>();
            for (DownloadItem item : allItems) {
                for (int c = 0; c < counts.length; c++) {
                    if (matchesCategoryFilter(item, c)) counts[c]++;
                }
                if (item.status == 1) {
                    activeCount++;
                    totalSpeed += item.speed;
                }
                if (!matchesCategoryFilter(item, selectedFilter)) continue;
                if (searchQuery != null && !searchQuery.isEmpty()) {
                    String fn = item.filename == null ? "" : item.filename.toLowerCase(Locale.US);
                    String u = item.url == null ? "" : item.url.toLowerCase(Locale.US);
                    if (!fn.contains(searchQuery) && !u.contains(searchQuery)) continue;
                }
                list.add(item);
            }

            if (sortMode == 1) {
                Collections.sort(list, Comparator.comparing(a -> a.filename == null ? "" : a.filename.toLowerCase(Locale.US)));
            } else if (sortMode == 2) {
                Collections.sort(list, (a, b) -> Long.compare(b.totalBytes, a.totalBytes));
            } else if (sortMode == 3) {
                Collections.sort(list, (a, b) -> Integer.compare(b.getProgressPercent(), a.getProgressPercent()));
            }

            if (navCategoryCounts != null) {
                for (int c = 0; c < navCategoryCounts.length; c++) {
                    if (navCategoryCounts[c] != null) navCategoryCounts[c].setText(String.valueOf(counts[c]));
                }
            }
            if (tvToolbarSubtitle != null && !browserVisible) {
                String label = filterLabel(selectedFilter);
                String statusSummary = activeCount > 0
                        ? (activeCount + " active · " + DownloadItem.formatBytes((long) totalSpeed) + "/s")
                        : (counts[0] + " downloads");
                tvToolbarSubtitle.setText(label + " · " + statusSummary);
            }
            if (tvDrawerStats != null) {
                tvDrawerStats.setText(counts[0] + " total · " + activeCount + " active");
            }

            adapter.updateList(list);
            if (!browserVisible) {
                layoutEmpty.setVisibility(list.isEmpty() ? View.VISIBLE : View.GONE);
            }
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    private void showAddDownloadDialog() {
        View dialogView = LayoutInflater.from(this).inflate(R.layout.dialog_add_download, null);
        TextInputEditText etUrl = dialogView.findViewById(R.id.etUrl);
        Slider sliderThreads = dialogView.findViewById(R.id.sliderThreads);

        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard != null && clipboard.hasPrimaryClip()) {
            ClipData.Item clipItem = clipboard.getPrimaryClip().getItemAt(0);
            if (clipItem != null && clipItem.getText() != null) {
                String text = clipItem.getText().toString().trim();
                if (text.startsWith("http://") || text.startsWith("https://") || text.startsWith("magnet:?")) {
                    etUrl.setText(text);
                }
            }
        }

        new MaterialAlertDialogBuilder(this)
                .setView(dialogView)
                .setPositiveButton("Download", (dialog, which) -> {
                    String raw = etUrl.getText() != null ? etUrl.getText().toString().trim() : "";
                    if (raw.isEmpty()) return;
                    int threads = (int) sliderThreads.getValue();
                    List<String> urls = allLinks(raw);
                    if (urls.isEmpty()) {
                        if (raw.startsWith("magnet:") || raw.contains("://")) startDownloadFromUrl(raw, threads);
                        else Toast.makeText(this, "No link found", Toast.LENGTH_SHORT).show();
                        return;
                    }
                    for (String u : urls) startDownloadFromUrl(u, threads);
                    if (urls.size() > 1) {
                        Toast.makeText(this, urls.size() + " downloads added", Toast.LENGTH_SHORT).show();
                    }
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void restartItem(DownloadItem item) {
        if (item == null) return;
        if (HlsEngine.owns(item.id)) {
            HlsEngine.get().pause(item.id);
            HlsEngine.get().resume(item.id);
        } else if (item.isTorrent) {
            TorrentEngine.get().remove(item.id);
            startDownloadFromUrl(item.url, item.threads);
        } else {
            nativeRestartDownload(item.id);
        }
        refreshDownloads();
    }

    private void copyItemUrl(DownloadItem item) {
        if (item == null) return;
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard != null) {
            clipboard.setPrimaryClip(ClipData.newPlainText("download url", item.url));
            Toast.makeText(this, "URL copied", Toast.LENGTH_SHORT).show();
        }
    }

    private void viewItemSegments(DownloadItem item) {
        if (item == null) return;
        String msg = item.isTorrent
                ? ("Torrent: " + item.filename
                    + "\nPeers: " + item.peers
                    + "\nSeeds: " + item.seeds
                    + "\nSpeed: " + item.getFormattedSpeed())
                : ("File: " + item.filename
                    + "\nConnections: " + item.threads + " parallel threads"
                    + "\nSpeed: " + item.getFormattedSpeed()
                    + "\nStatus: " + item.status);
        new MaterialAlertDialogBuilder(this)
                .setTitle("Segment & Connection Details")
                .setMessage(msg)
                .setPositiveButton("OK", null)
                .show();
    }

    private void openDownloadsFolder() {
        File destFolder = AppSettings.downloadDir(this);
        if (destFolder == null) return;
        Intent intent = new Intent(Intent.ACTION_VIEW);
        intent.setDataAndType(Uri.parse(destFolder.getAbsolutePath()), "resource/folder");
        try {
            startActivity(Intent.createChooser(intent, "Open downloads folder"));
        } catch (Exception e) {
            Toast.makeText(this, destFolder.getAbsolutePath(), Toast.LENGTH_LONG).show();
        }
    }

    private void clearCompleted() {
        try {
            String jsonStr = nativeGetAllDownloads();
            if (jsonStr == null || jsonStr.isEmpty()) return;
            JSONArray arr = new JSONArray(jsonStr);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject obj = arr.getJSONObject(i);
                if (obj.getInt("status") == 3) {
                    nativeRemoveDownload(obj.getInt("id"), false);
                }
            }
            for (TorrentEngine.Snapshot snap : TorrentEngine.get().snapshots()) {
                if (snap.status == 3) TorrentEngine.get().remove(snap.id);
            }
            store.deleteCompleted();
            refreshDownloads();
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    private void showAbout() {
        new MaterialAlertDialogBuilder(this)
                .setTitle("About 1nternet Downloader")
                .setMessage("1nternet Downloader v1.0.0\n\nHTTP segmented downloads and BitTorrent/magnet on Android, plus pause, resume, browser grabber, and SQLite history.")
                .setPositiveButton("OK", null)
                .show();
    }

    private void showAddTorrentDialog() {
        new MaterialAlertDialogBuilder(this)
                .setTitle("Add torrent")
                .setItems(new CharSequence[]{"Magnet or HTTP .torrent URL", "Open .torrent file"}, (dialog, which) -> {
                    if (which == 0) showAddDownloadDialog();
                    else torrentPicker.launch(new String[]{"application/x-bittorrent", "*/*"});
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void onTorrentPicked(Uri uri) {
        if (uri == null) return;
        File local = copyUriToCache(uri, "picked.torrent");
        if (local == null) {
            Toast.makeText(this, "Could not read torrent file", Toast.LENGTH_LONG).show();
            return;
        }
        startDownloadFromUrl(local.getAbsolutePath(), 1);
    }

    private File copyUriToCache(Uri uri, String name) {
        File out = new File(getCacheDir(), System.currentTimeMillis() + "-" + name);
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream os = new FileOutputStream(out)) {
            if (in == null) return null;
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
            return out;
        } catch (Exception e) {
            return null;
        }
    }

    /** Settings › Finished downloads: drop list entries finished more than N days ago. */
    private void removeOldFinished() {
        int days = new AppSettings(this).removeAfterDays();
        if (days <= 0) return;
        long cutoff = System.currentTimeMillis() - days * 86_400_000L;
        for (DownloadStore.Record r : store.loadAll()) {
            if (r.status != 3 || r.finishedAt <= 0 || r.finishedAt >= cutoff) continue;
            if (r.torrent) {
                for (TorrentEngine.Snapshot snap : TorrentEngine.get().snapshots()) {
                    if (r.url.equals(snap.source)) TorrentEngine.get().remove(snap.id);
                }
            }
            store.delete(r.url); // the file itself is kept
        }
    }

    /** Settings (all keys) and the download list as one JSON file. */
    private void writeBackup(Uri uri) {
        if (uri == null) return;
        try {
            JSONObject root = new JSONObject();
            JSONObject prefs = new JSONObject();
            for (Map.Entry<String, ?> e : new AppSettings(this).raw().getAll().entrySet()) {
                prefs.put(e.getKey(), e.getValue());
            }
            root.put("settings", prefs);
            JSONArray list = new JSONArray();
            for (DownloadStore.Record r : store.loadAll()) {
                JSONObject o = new JSONObject();
                o.put("url", r.url);
                o.put("filename", r.filename);
                o.put("status", r.status);
                o.put("torrent", r.torrent);
                list.put(o);
            }
            root.put("downloads", list);
            try (OutputStream os = getContentResolver().openOutputStream(uri)) {
                if (os == null) throw new IOException("can't write there");
                os.write(root.toString(2).getBytes("UTF-8"));
            }
            Toast.makeText(this, "Backup saved (" + list.length() + " downloads)", Toast.LENGTH_SHORT).show();
        } catch (Exception e) {
            Toast.makeText(this, "Couldn't save the backup: " + e.getMessage(), Toast.LENGTH_LONG).show();
        }
    }

    /** Restores settings, and re-adds unfinished downloads that aren't in the list. */
    private void readBackup(Uri uri) {
        if (uri == null) return;
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            if (in == null) throw new IOException("can't read that file");
            ByteArrayOutputStream buf = new ByteArrayOutputStream();
            byte[] b = new byte[8192];
            int n;
            while ((n = in.read(b)) > 0) buf.write(b, 0, n);
            JSONObject root = new JSONObject(buf.toString("UTF-8"));
            SharedPreferences.Editor ed = new AppSettings(this).raw().edit();
            JSONObject prefs = root.optJSONObject("settings");
            if (prefs != null) {
                Iterator<String> keys = prefs.keys();
                while (keys.hasNext()) {
                    String k = keys.next();
                    Object v = prefs.get(k);
                    if (v instanceof Boolean) ed.putBoolean(k, (Boolean) v);
                    else if (v instanceof Integer) ed.putInt(k, (Integer) v);
                    else if (v instanceof Long) ed.putLong(k, (Long) v);
                    else if (v instanceof String) ed.putString(k, (String) v);
                }
                ed.apply();
            }
            Set<String> known = new HashSet<>();
            for (DownloadStore.Record r : store.loadAll()) known.add(r.url);
            JSONArray list = root.optJSONArray("downloads");
            int added = 0;
            if (list != null) {
                for (int i = 0; i < list.length(); i++) {
                    JSONObject o = list.getJSONObject(i);
                    String url = o.optString("url");
                    if (url.isEmpty() || known.contains(url) || o.optInt("status") == 3) continue;
                    startDownloadFromUrl(url);
                    added++;
                }
            }
            Toast.makeText(this, "Restored settings; re-added " + added + " unfinished downloads", Toast.LENGTH_LONG).show();
        } catch (Exception e) {
            Toast.makeText(this, "Couldn't restore: " + e.getMessage(), Toast.LENGTH_LONG).show();
        }
    }

    private void restorePersistedDownloads() {
        restoring = true;
        File destFolder = AppSettings.downloadDir(this);
        for (DownloadStore.Record record : store.loadAll()) {
            if (record.torrent) {
                File save = record.destination != null ? new File(record.destination) : destFolder;
                TorrentEngine.get().add(record.url, save);
            } else if (record.status != 3) {
                int id = nativeStartDownload(record.url, record.destination, record.threads > 0 ? record.threads : 4);
                if (record.status == 2) nativePauseDownload(id);
            }
        }
        restoring = false;
    }

    @Override
    public void onPause(DownloadItem item) {
        if (HlsEngine.owns(item.id)) HlsEngine.get().pause(item.id);
        else if (item.isTorrent) TorrentEngine.get().pause(item.id);
        else nativePauseDownload(item.id);
        refreshDownloads();
    }

    @Override
    public void onResume(DownloadItem item) {
        if (HlsEngine.owns(item.id)) HlsEngine.get().resume(item.id);
        else if (item.isTorrent) TorrentEngine.get().resume(item.id);
        else nativeResumeDownload(item.id);
        refreshDownloads();
    }

    @Override
    public void onCancel(DownloadItem item) {
        if (HlsEngine.owns(item.id)) HlsEngine.get().remove(item.id, false);
        else if (item.isTorrent) TorrentEngine.get().remove(item.id);
        else nativeRemoveDownload(item.id, false);
        store.delete(item.url);
        refreshDownloads();
    }

    @Override
    public void onRowMenu(View anchor, DownloadItem item) {
        PopupMenu popup = new PopupMenu(this, anchor);
        if (item.status == 1) {
            popup.getMenu().add(0, 1, 0, "Pause");
        } else if (item.status == 3) {
            popup.getMenu().add(0, 2, 0, "Open file");
        } else {
            popup.getMenu().add(0, 3, 0, "Resume / Start");
        }
        popup.getMenu().add(0, 4, 1, "Restart download");
        popup.getMenu().add(0, 5, 2, "Segment & connection details");
        popup.getMenu().add(0, 6, 3, "Copy URL");
        popup.getMenu().add(0, 7, 4, "Delete from list");
        popup.setOnMenuItemClickListener(mi -> {
            switch (mi.getItemId()) {
                case 1: onPause(item); return true;
                case 2: onOpen(item); return true;
                case 3: onResume(item); return true;
                case 4: restartItem(item); return true;
                case 5: viewItemSegments(item); return true;
                case 6: copyItemUrl(item); return true;
                case 7: onCancel(item); return true;
                default: return false;
            }
        });
        popup.show();
    }

    @Override
    public void onOpen(DownloadItem item) {
        File f = new File(item.destination);
        if (item.isTorrent) {
            new MaterialAlertDialogBuilder(this)
                    .setTitle(item.filename)
                    .setItems(new String[] {"Open folder", "Add a tracker…"}, (d, which) -> {
                        if (which == 0) openFile(item);
                        else askTracker(item.id);
                    })
                    .show();
            return;
        }
        if (!f.isFile()) {
            openFile(item);
            return;
        }
        List<String> options = new ArrayList<>(Arrays.asList("Open", "Verify checksum…"));
        if (FileTools.canMoveToDownloads()) options.add("Move to Download/" + FileTools.PUBLIC_FOLDER);
        final boolean zip = f.getName().toLowerCase(Locale.US).endsWith(".zip");
        if (zip) options.add("Extract here");
        new MaterialAlertDialogBuilder(this)
                .setTitle(item.filename)
                .setItems(options.toArray(new String[0]), (d, which) -> {
                    if (which == 0) openFile(item);
                    else if (which == 1) askChecksum(f);
                    else if (zip && which == options.size() - 1) extractZip(f);
                    else new Thread(() -> {
                        Uri moved = FileTools.moveToDownloads(this, f);
                        runOnUiThread(() -> Toast.makeText(this, moved != null
                                ? "Moved to Download/" + FileTools.PUBLIC_FOLDER : "Couldn't move the file", Toast.LENGTH_LONG).show());
                    }, "move").start();
                })
                .show();
    }

    private void askTracker(int id) {
        EditText input = new EditText(this);
        input.setHint("udp://tracker.example.org:1337/announce");
        new MaterialAlertDialogBuilder(this)
                .setTitle("Add a tracker")
                .setView(input)
                .setPositiveButton("Add", (d, w) -> {
                    String url = input.getText().toString().trim();
                    boolean ok = (url.startsWith("udp://") || url.startsWith("http://") || url.startsWith("https://"))
                            && TorrentEngine.get().addTracker(id, url);
                    Toast.makeText(this, ok ? "Tracker added" : "Couldn't add it (needs udp://, http:// or https://)", Toast.LENGTH_LONG).show();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    /** Settings-free checksum check: paste the published MD5, SHA-1 or SHA-256. */
    private void askChecksum(File f) {
        EditText input = new EditText(this);
        input.setHint("Paste the MD5, SHA-1 or SHA-256 (or leave empty to see SHA-256)");
        new MaterialAlertDialogBuilder(this)
                .setTitle("Verify " + f.getName())
                .setView(input)
                .setPositiveButton("Check", (d, w) -> {
                    String expected = input.getText().toString().trim().toLowerCase(Locale.US).replaceAll("^(md5|sha-?1|sha-?256)[:= ]*", "");
                    String algo = expected.isEmpty() ? "SHA-256" : FileTools.algorithmFor(expected);
                    if (algo == null || !expected.matches("[0-9a-f]*")) {
                        Toast.makeText(this, "That isn't an MD5 (32), SHA-1 (40) or SHA-256 (64) value", Toast.LENGTH_LONG).show();
                        return;
                    }
                    Toast.makeText(this, "Computing " + algo + "…", Toast.LENGTH_SHORT).show();
                    new Thread(() -> {
                        String msg;
                        try {
                            String got = FileTools.hash(f, algo);
                            if (expected.isEmpty()) {
                                copyToClipboard(got);
                                msg = "SHA-256 (copied): " + got;
                            } else {
                                msg = got.equals(expected) ? algo + " matches. The file is intact." : algo + " doesn't match!\nExpected " + expected + "\nGot " + got;
                            }
                        } catch (Exception e) {
                            msg = "Couldn't read the file: " + e.getMessage();
                        }
                        final String text = msg;
                        runOnUiThread(() -> new MaterialAlertDialogBuilder(this).setTitle("Checksum").setMessage(text).setPositiveButton("OK", null).show());
                    }, "checksum").start();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void openFile(DownloadItem item) {
        try {
            File file = new File(item.destination);
            Uri moved = FileTools.movedUri(this, item.destination);
            if (!file.exists() && moved != null) {
                Intent intent = new Intent(Intent.ACTION_VIEW);
                intent.setDataAndType(moved, "*/*");
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                startActivity(Intent.createChooser(intent, "Open file"));
                return;
            }
            if (!file.exists()) {
                Toast.makeText(this, "File not found: " + item.destination, Toast.LENGTH_LONG).show();
                return;
            }
            Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
            Intent intent = new Intent(Intent.ACTION_VIEW);
            intent.setDataAndType(uri, "*/*");
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            startActivity(Intent.createChooser(intent, "Open file"));
        } catch (Exception e) {
            Toast.makeText(this, item.destination, Toast.LENGTH_LONG).show();
        }
    }
}
