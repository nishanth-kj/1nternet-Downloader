package com.nishanth_kj.internetdownloader;

import android.annotation.TargetApi;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;
import java.util.Locale;

/** Checksums and moving finished files into the phone's Downloads folder. */
public final class FileTools {
    /** Folder under the shared Downloads folder that finished files are moved to. */
    public static final String PUBLIC_FOLDER = "1nternet Downloader";

    private FileTools() {}

    /** Picks the algorithm from the length of the expected hex value (32/40/64). */
    public static String algorithmFor(String hex) {
        switch (hex.trim().length()) {
            case 32: return "MD5";
            case 40: return "SHA-1";
            case 64: return "SHA-256";
            default: return null;
        }
    }

    /** Lowercase hex digest of a file. */
    public static String hash(File file, String algorithm) throws Exception {
        MessageDigest md = MessageDigest.getInstance(algorithm);
        try (InputStream in = new FileInputStream(file)) {
            byte[] buf = new byte[256 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
        }
        StringBuilder sb = new StringBuilder();
        for (byte b : md.digest()) sb.append(String.format(Locale.US, "%02x", b));
        return sb.toString();
    }

    /** True when the phone's shared Downloads folder can be written without extra permissions. */
    public static boolean canMoveToDownloads() {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q;
    }

    /**
     * Copies the file into Download/1nternet Downloader through MediaStore and deletes the
     * original. Returns the new item's content URI, or null if it couldn't be moved.
     */
    @TargetApi(29)
    public static Uri moveToDownloads(Context context, File file) {
        if (!canMoveToDownloads() || file == null || !file.isFile()) return null;
        ContentResolver cr = context.getContentResolver();
        ContentValues values = new ContentValues();
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, file.getName());
        values.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/" + PUBLIC_FOLDER);
        values.put(MediaStore.MediaColumns.IS_PENDING, 1);
        Uri uri = cr.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
        if (uri == null) return null;
        try (InputStream in = new FileInputStream(file); OutputStream out = cr.openOutputStream(uri)) {
            if (out == null) throw new Exception("no output stream");
            byte[] buf = new byte[256 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        } catch (Exception e) {
            cr.delete(uri, null, null);
            return null;
        }
        values.clear();
        values.put(MediaStore.MediaColumns.IS_PENDING, 0);
        cr.update(uri, values, null, null);
        //noinspection ResultOfMethodCallIgnored
        file.delete();
        // Remember where it went, so Open still works.
        context.getSharedPreferences("moved_files", Context.MODE_PRIVATE).edit()
                .putString(file.getAbsolutePath(), uri.toString()).apply();
        return uri;
    }

    /** Where a moved file lives now, or null. */
    public static Uri movedUri(Context context, String originalPath) {
        String s = context.getSharedPreferences("moved_files", Context.MODE_PRIVATE).getString(originalPath, null);
        return s == null ? null : Uri.parse(s);
    }
}
