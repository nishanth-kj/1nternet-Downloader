package com.nishanth_kj.internetdownloader;

import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;
import org.json.JSONArray;

/** Quick Settings tile: pauses everything if anything is downloading, else resumes all. */
public class PauseResumeTile extends TileService {
    @Override
    public void onStartListening() {
        update();
    }

    @Override
    public void onClick() {
        if (anyActive()) {
            NativeEngine.pauseAll();
            TorrentEngine.get().pauseAll();
            HlsEngine.get().pauseAll();
            DirectFetch.get().pauseAll();
        } else {
            NativeEngine.resumeAll();
            TorrentEngine.get().resumeAll();
            HlsEngine.get().resumeAll();
            DirectFetch.get().resumeAll();
            DownloadService.ensureRunning(this);
        }
        update();
    }

    private static boolean anyActive() {
        try {
            JSONArray arr = new JSONArray(NativeEngine.getAllDownloads());
            for (int i = 0; i < arr.length(); i++) {
                if (arr.getJSONObject(i).getInt("status") == 1) return true;
            }
        } catch (Exception ignored) {
            // nothing loaded yet
        }
        for (TorrentEngine.Snapshot s : TorrentEngine.get().snapshots()) {
            if (s.status == 1) return true;
        }
        for (HlsEngine.Snapshot s : HlsEngine.get().snapshots()) {
            if (s.status == 1) return true;
        }
        for (DirectFetch.Snapshot s : DirectFetch.get().snapshots()) {
            if (s.status == 1) return true;
        }
        return false;
    }

    private void update() {
        Tile tile = getQsTile();
        if (tile == null) return;
        boolean active = anyActive();
        tile.setState(active ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
        tile.setLabel(active ? "Pause downloads" : "Resume downloads");
        tile.updateTile();
    }
}
