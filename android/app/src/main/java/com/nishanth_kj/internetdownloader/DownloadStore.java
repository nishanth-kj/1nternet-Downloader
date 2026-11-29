package com.nishanth_kj.internetdownloader;

import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;
import java.util.ArrayList;
import java.util.List;

/** App-private SQLite history for the Android project. Not the desktop core/downloads.db. */
public final class DownloadStore extends SQLiteOpenHelper {
    public static final class Record {
        public String url;
        public String destination;
        public String filename;
        public int threads;
        public boolean torrent;
        public int status;
        /** When it finished (ms since epoch), or 0. */
        public long finishedAt;
    }

    public DownloadStore(Context context) {
        super(context, "downloads.db", null, 2);
    }

    @Override
    public void onCreate(SQLiteDatabase db) {
        db.execSQL("CREATE TABLE downloads ("
                + "url TEXT PRIMARY KEY NOT NULL,"
                + "destination TEXT,"
                + "filename TEXT,"
                + "threads INTEGER,"
                + "is_torrent INTEGER,"
                + "status INTEGER,"
                + "finished_at INTEGER)");
    }

    @Override
    public void onUpgrade(SQLiteDatabase db, int oldVersion, int newVersion) {
        if (oldVersion < 2) {
            db.execSQL("ALTER TABLE downloads ADD COLUMN finished_at INTEGER");
        }
    }

    /** Saves a download's state; keeps (or sets, on finishing) its finish time. */
    public void upsert(String url, String destination, String filename, int threads, boolean torrent, int status) {
        ContentValues values = new ContentValues();
        values.put("destination", destination);
        values.put("filename", filename);
        values.put("threads", threads);
        values.put("is_torrent", torrent ? 1 : 0);
        values.put("status", status);
        SQLiteDatabase db = getWritableDatabase();
        if (db.update("downloads", values, "url=?", new String[]{url}) == 0) {
            values.put("url", url);
            db.insertWithOnConflict("downloads", null, values, SQLiteDatabase.CONFLICT_IGNORE);
        }
        if (status == 3) {
            ContentValues done = new ContentValues();
            done.put("finished_at", System.currentTimeMillis());
            db.update("downloads", done, "url=? AND finished_at IS NULL", new String[]{url});
        }
    }

    public void delete(String url) {
        getWritableDatabase().delete("downloads", "url=?", new String[]{url});
    }

    public void deleteCompleted() {
        getWritableDatabase().delete("downloads", "status=?", new String[]{"3"});
    }

    public List<Record> loadAll() {
        List<Record> records = new ArrayList<>();
        try (Cursor cursor = getReadableDatabase().query("downloads", null, null, null, null, null, null)) {
            while (cursor.moveToNext()) {
                Record record = new Record();
                record.url = cursor.getString(cursor.getColumnIndexOrThrow("url"));
                record.destination = cursor.getString(cursor.getColumnIndexOrThrow("destination"));
                record.filename = cursor.getString(cursor.getColumnIndexOrThrow("filename"));
                record.threads = cursor.getInt(cursor.getColumnIndexOrThrow("threads"));
                record.torrent = cursor.getInt(cursor.getColumnIndexOrThrow("is_torrent")) != 0;
                record.status = cursor.getInt(cursor.getColumnIndexOrThrow("status"));
                int fin = cursor.getColumnIndex("finished_at");
                record.finishedAt = fin >= 0 && !cursor.isNull(fin) ? cursor.getLong(fin) : 0;
                records.add(record);
            }
        }
        return records;
    }
}
