package io.github.meivinbemiktzat.pixalbum;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.ProgressBar;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import javax.net.ssl.SSLException;
import org.libsdl.app.SDLActivity;

/** The window of the program, and the parts of Android that only Java can reach. Called from src/px/droid.rs. */
public class PixActivity extends SDLActivity {
    private static final int ASK_FILES = 71, ASK_RIGHTS = 72;
    private static final Object NOTHING = new Object();
    private static final LinkedBlockingQueue<Object> answers = new LinkedBlockingQueue<>();
    /** Exported file or folder in private storage, and where the user asked to keep it. */
    private static final Map<String, Uri> targets = new HashMap<>(), opened = new HashMap<>();
    private static final List<Intent> shared = new ArrayList<>();
    private static boolean ready;

    static native void insets(int l, int t, int r, int b, int keyboard);
    static native void dropped(String paths);

    // ---------------------------------------------------------------- window
    @Override protected String[] getLibraries() { return new String[]{"SDL3", "main"}; }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(null);
        if (isFinishing()) return;
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v, in) -> { measure(in); return v.onApplyWindowInsets(in); });
        style(); share(getIntent());
    }
    @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); setIntent(i); share(i); }

    /** The program draws behind the system bars and keeps its own distance from them. */
    @SuppressWarnings("deprecation") private void style() {
        Window w = getWindow(); w.setStatusBarColor(0); w.setNavigationBarColor(0); w.clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        if (Build.VERSION.SDK_INT >= 28) { WindowManager.LayoutParams a = w.getAttributes(); a.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES; w.setAttributes(a); }
        if (Build.VERSION.SDK_INT >= 29) w.setNavigationBarContrastEnforced(false);
        if (Build.VERSION.SDK_INT >= 30) w.setDecorFitsSystemWindows(false);
        else w.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        w.getDecorView().requestApplyInsets();
    }
    @Override protected boolean sendCommand(int command, Object data) {
        if (command == COMMAND_CHANGE_WINDOW_STYLE) { runOnUiThread(this::style); return true; }
        return super.sendCommand(command, data);
    }
    @SuppressWarnings("deprecation") private void measure(WindowInsets in) {
        if (Build.VERSION.SDK_INT >= 30) { Insets a = in.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()); insets(a.left, a.top, a.right, a.bottom, in.getInsets(WindowInsets.Type.ime()).bottom); return; }
        int b = in.getSystemWindowInsetBottom(), s = Math.min(b, in.getStableInsetBottom()); boolean kb = b > s + 60 * getResources().getDisplayMetrics().density;
        insets(in.getSystemWindowInsetLeft(), in.getSystemWindowInsetTop(), in.getSystemWindowInsetRight(), kb ? s : b, kb ? b : 0);
    }
    /** Phones stay upright; tablets turn freely. */
    @Override public void setOrientationBis(int w, int h, boolean resizable, String hint) {
        setRequestedOrientation(getResources().getConfiguration().smallestScreenWidthDp < 600 ? ActivityInfo.SCREEN_ORIENTATION_PORTRAIT : ActivityInfo.SCREEN_ORIENTATION_FULL_USER);
    }
    private void say(String s) { runOnUiThread(() -> Toast.makeText(this, s, Toast.LENGTH_LONG).show()); }

    // ---------------------------------------------------------------- start
    /** Unpacks the pictures, fonts and models once after every installation. Returns an error or null. */
    public String prepare() {
        try {
            wipe(new File(getCacheDir(), "export")); File out = new File(getFilesDir(), "assets"), mark = new File(out, ".stamp");
            String stamp = Long.toString(getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime);
            if (!mark.exists() || !stamp.equals(new String(slurp(new FileInputStream(mark), 99), StandardCharsets.UTF_8))) {
                File n = new File(getFilesDir(), "assets.new"); wipe(n); String root = n.getCanonicalPath() + File.separator;
                try (ZipInputStream z = new ZipInputStream(getAssets().open("assets.zip"))) {
                    for (ZipEntry e; (e = z.getNextEntry()) != null; ) {
                        File f = new File(n, e.getName()); if (!f.getCanonicalPath().startsWith(root)) continue;
                        if (e.isDirectory()) { f.mkdirs(); continue; } f.getParentFile().mkdirs(); try (OutputStream o = new FileOutputStream(f)) { pour(z, o, null); }
                    }
                }
                try (OutputStream o = new FileOutputStream(new File(n, ".stamp"))) { o.write(stamp.getBytes(StandardCharsets.UTF_8)); }
                wipe(out); if (!n.renameTo(out)) return "לא ניתן לשמור את קובצי התוכנה";
            }
            synchronized (shared) { ready = true; } take(); return null;
        } catch (Exception e) { return "אין מספיק מקום פנוי במכשיר, או שההתקנה פגומה (" + e.getMessage() + ")"; }
    }
    public String files() { return getFilesDir().getPath(); }
    public String libs() { return getApplicationInfo().nativeLibraryDir; }

    // ---------------------------------------------------------------- pictures shared from other apps
    private void share(Intent i) {
        String a = i == null ? null : i.getAction(); if (!Intent.ACTION_SEND.equals(a) && !Intent.ACTION_SEND_MULTIPLE.equals(a)) return;
        if ((i.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        synchronized (shared) { shared.add(i); } take();
    }
    private void take() {
        List<Intent> l; synchronized (shared) { if (!ready || shared.isEmpty()) return; l = new ArrayList<>(shared); shared.clear(); }
        new Thread(() -> { List<Uri> u = new ArrayList<>(); for (Intent i : l) u.addAll(uris(i)); String[] p = bring(u, "imports"); if (p != null && p.length > 0) dropped(String.join("\n", p)); }).start();
    }
    @SuppressWarnings("deprecation") private static List<Uri> uris(Intent i) {
        List<Uri> v = new ArrayList<>(); ClipData c = i.getClipData(); if (c != null) for (int k = 0; k < c.getItemCount(); k++) if (c.getItemAt(k).getUri() != null) v.add(c.getItemAt(k).getUri());
        if (v.isEmpty() && i.getData() != null) v.add(i.getData());
        if (v.isEmpty()) { ArrayList<Uri> m = null; try { m = i.getParcelableArrayListExtra(Intent.EXTRA_STREAM); } catch (RuntimeException ignored) { } if (m != null) v.addAll(m); else { try { Uri u = i.getParcelableExtra(Intent.EXTRA_STREAM); if (u != null) v.add(u); } catch (RuntimeException ignored) { } } }
        return v;
    }

    // ---------------------------------------------------------------- choosing files
    /** kind: 0 picture folder, 1 pictures, 2 save a PDF, 3 AI model, 4 folder to save into. Waits for the user. */
    public String[] pick(int kind, String name) {
        if (kind < 2) rights();
        Intent i; if (kind == 0 || kind == 4) i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        else if (kind == 2) i = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/pdf").putExtra(Intent.EXTRA_TITLE, name + ".pdf");
        else i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(kind == 1 ? "image/*" : "*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | (kind == 2 || kind == 4 ? Intent.FLAG_GRANT_WRITE_URI_PERMISSION : 0) | (kind == 0 ? Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION : 0));
        i.putExtra("android.content.extra.SHOW_ADVANCED", true).putExtra("android.provider.extra.SHOW_ADVANCED", true); // older systems hide the internal storage otherwise
        answers.clear(); runOnUiThread(() -> { try { startActivityForResult(i, ASK_FILES); } catch (ActivityNotFoundException e) { say("במכשיר הזה אין מסך לבחירת קבצים"); answers.add(NOTHING); } });
        Object a = answer(); if (!(a instanceof Intent)) return null; Intent r = (Intent) a;
        try {
            if (kind == 1) return bring(uris(r), "imports"); if (kind == 3) return bring(uris(r), "models"); Uri u = r.getData(); if (u == null) return null;
            if (kind == 0) { try { getContentResolver().takePersistableUriPermission(u, Intent.FLAG_GRANT_READ_URI_PERMISSION); } catch (SecurityException ignored) { } return folder(u); }
            File d = new File(getCacheDir(), "export/" + System.nanoTime()); if (!d.mkdirs()) return null;
            if (kind == 4) { targets.put(d.getPath(), DocumentsContract.buildDocumentUriUsingTree(u, DocumentsContract.getTreeDocumentId(u))); return new String[]{d.getPath()}; }
            String n = clean(info(u).name); if (!n.toLowerCase(Locale.ROOT).endsWith(".pdf")) n += ".pdf"; String p = new File(d, n).getPath(); targets.put(p, u); return new String[]{p};
        } catch (RuntimeException e) { say("לא ניתן לפתוח את המיקום שנבחר"); return null; }
    }
    /** Android 14 can leave the screen slightly dark after a system window closes; asking for a tiny dimming and ending it clears that. */
    private boolean dimmed;
    @Override protected void onResume() {
        super.onResume(); if (!dimmed || Build.VERSION.SDK_INT < 33) return; dimmed = false; View v = getWindow().getDecorView();
        v.postDelayed(() -> { Window w = getWindow(); w.setDimAmount(0.01f); w.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND); v.postDelayed(() -> w.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND), 500); }, 700);
    }
    private Object answer() { try { return answers.take(); } catch (InterruptedException e) { return NOTHING; } }
    @Override protected void onActivityResult(int code, int result, Intent data) { if (code == ASK_FILES) { dimmed = true; answers.add(result == Activity.RESULT_OK && data != null ? data : NOTHING); } else super.onActivityResult(code, result, data); }
    @Override public void onRequestPermissionsResult(int code, String[] p, int[] r) { if (code == ASK_RIGHTS) answers.add(NOTHING); else super.onRequestPermissionsResult(code, p, r); }
    /** With permission, pictures are used in place. Without it they are copied, so refusing is fine. */
    private void rights() {
        String p = Build.VERSION.SDK_INT >= 33 ? "android.permission.READ_MEDIA_IMAGES" : "android.permission.READ_EXTERNAL_STORAGE"; if (checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED) return;
        SharedPreferences s = getPreferences(MODE_PRIVATE); if (s.getBoolean("asked", false)) return; s.edit().putBoolean("asked", true).apply();
        answers.clear(); runOnUiThread(() -> requestPermissions(Build.VERSION.SDK_INT >= 34 ? new String[]{p, "android.permission.READ_MEDIA_VISUAL_USER_SELECTED"} : new String[]{p}, ASK_RIGHTS)); answer();
        try { Thread.sleep(400); } catch (InterruptedException ignored) { }
    }

    private static class Doc { String id, name = "", mime = ""; long size = -1, time; Uri uri; File to; }
    private Doc info(Uri u) {
        Doc d = new Doc(); d.uri = u; try (Cursor c = getContentResolver().query(u, null, null, null, null)) { if (c != null && c.moveToFirst()) { d.name = text(c, OpenableColumns.DISPLAY_NAME); d.size = num(c, OpenableColumns.SIZE, -1); d.time = num(c, Document.COLUMN_LAST_MODIFIED, 0); } } catch (RuntimeException ignored) { }
        if (d.name.isEmpty()) d.name = u.getLastPathSegment() == null ? "" : u.getLastPathSegment(); String m = getContentResolver().getType(u); if (m != null) d.mime = m; return d;
    }
    private static String text(Cursor c, String n) { int k = c.getColumnIndex(n); String s = k < 0 ? null : c.getString(k); return s == null ? "" : s; }
    private static long num(Cursor c, String n, long d) { int k = c.getColumnIndex(n); return k < 0 || c.isNull(k) ? d : c.getLong(k); }
    private static String clean(String s) { s = s.replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]", " ").trim(); return s.isEmpty() || s.startsWith(".") ? "file" + s : s; }
    private static boolean picture(String name, String mime) { String n = name.toLowerCase(Locale.ROOT); return !n.startsWith(".") && n.matches(".*\\.(jpe?g|png|bmp|tiff?|webp|hei[cf]|jfif|gif)"); }
    /** The place of a document in the shared storage, or null when it is somewhere else. */
    private String place(Uri u) {
        try {
            String a = u.getAuthority(), id = DocumentsContract.isDocumentUri(this, u) ? DocumentsContract.getDocumentId(u) : null;
            if (id == null) return "media".equals(a) ? data(u) : null; int k = id.indexOf(':'); String v = k < 0 ? id : id.substring(0, k), rest = k < 0 ? "" : id.substring(k + 1);
            if ("com.android.externalstorage.documents".equals(a)) { File b = v.equals("primary") ? Environment.getExternalStorageDirectory() : v.equals("home") ? Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS) : new File("/storage/" + v); return rest.isEmpty() ? b.getPath() : new File(b, rest).getPath(); }
            if ("com.android.providers.downloads.documents".equals(a)) { if (v.equals("raw")) return rest; if (id.equals("downloads")) return Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).getPath(); if (v.equals("msf") || v.equals("msd")) return data(MediaStore.Files.getContentUri("external", Long.parseLong(rest))); }
            if ("com.android.providers.media.documents".equals(a) && v.equals("image")) return data(Uri.withAppendedPath(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, rest));
        } catch (RuntimeException ignored) { }
        return null;
    }
    private String data(Uri u) { try (Cursor c = getContentResolver().query(u, new String[]{"_data"}, null, null, null)) { return c != null && c.moveToFirst() ? c.getString(0) : null; } catch (RuntimeException e) { return null; } }
    private static boolean readable(String p) { if (p == null) return false; File f = new File(p); if (!f.isFile()) return false; try (FileInputStream i = new FileInputStream(f)) { return i.read() >= 0; } catch (IOException e) { return false; } }

    /** Files the user chose: used in place when possible, otherwise copied into the program's storage. */
    private String[] bring(List<Uri> l, String into) {
        List<String> out = new ArrayList<>(); List<Doc> copy = new ArrayList<>();
        for (Uri u : l) {
            if (!ContentResolver.SCHEME_CONTENT.equals(u.getScheme())) continue; String p = place(u); if (readable(p)) { out.add(p); continue; }
            Doc d = info(u); String n = clean(d.name); if (into.equals("imports")) { if (!picture(n, d.mime)) { String e = android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(d.mime); if (e != null) n += "." + e; } d.to = new File(getFilesDir(), "imports/f" + hash(u.toString()) + "/" + n); } else d.to = new File(getFilesDir(), into + "/" + n);
            copy.add(d); out.add(d.to.getPath());
        }
        return fetch(copy) ? out.toArray(new String[0]) : null;
    }
    private String[] folder(Uri tree) {
        Uri root = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree)); String base = place(root); File own = new File(getFilesDir(), "imports/t" + hash(tree.toString()));
        List<Doc> all = new ArrayList<>(), copy = new ArrayList<>(); walk(tree, DocumentsContract.getTreeDocumentId(tree), own, all, 0); if (all.isEmpty()) { say("לא נמצאו תמונות בתיקייה הזאת"); return null; }
        for (Doc d : all) if (!readable(place(d.uri))) copy.add(d);
        List<String> out = new ArrayList<>(); if (copy.size() < all.size() && base != null) out.add(base); if (!copy.isEmpty()) { getPreferences(MODE_PRIVATE).edit().putString(own.getPath(), tree.toString()).apply(); if (!fetch(copy)) return null; out.add(own.getPath()); }
        return out.toArray(new String[0]);
    }
    /** Brings new pictures from a folder that could only be copied. */
    public void refresh(String dir) {
        String t = getPreferences(MODE_PRIVATE).getString(dir, null); if (t == null) return; Uri tree = Uri.parse(t); List<Doc> all = new ArrayList<>(), copy = new ArrayList<>();
        try { walk(tree, DocumentsContract.getTreeDocumentId(tree), new File(dir), all, 0); } catch (RuntimeException e) { return; } for (Doc d : all) if (!readable(place(d.uri))) copy.add(d); fetch(copy);
    }
    private void walk(Uri tree, String id, File to, List<Doc> out, int depth) {
        if (depth > 12) return; List<Doc> dirs = new ArrayList<>();
        try (Cursor c = getContentResolver().query(DocumentsContract.buildChildDocumentsUriUsingTree(tree, id), new String[]{Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED}, null, null, null)) {
            while (c != null && c.moveToNext()) { Doc d = new Doc(); d.id = c.getString(0); d.name = c.isNull(1) ? "" : c.getString(1); d.mime = c.isNull(2) ? "" : c.getString(2); d.size = c.isNull(3) ? -1 : c.getLong(3); d.time = c.isNull(4) ? 0 : c.getLong(4); d.uri = DocumentsContract.buildDocumentUriUsingTree(tree, d.id); if (d.name.startsWith(".")) continue; d.to = new File(to, clean(d.name)); if (Document.MIME_TYPE_DIR.equals(d.mime)) dirs.add(d); else if (picture(d.name, d.mime)) out.add(d); }
        } catch (RuntimeException e) { if (depth == 0) throw e; }
        for (Doc d : dirs) walk(tree, d.id, d.to, out, depth + 1);
    }

    // ---------------------------------------------------------------- copying
    /** A small window that appears when copying takes time. */
    private class Wait { volatile boolean stop, over; long total, done, shown; AlertDialog box; ProgressBar bar;
        Wait(String title) { getWindow().getDecorView().postDelayed(() -> { if (over || isFinishing()) return; bar = new ProgressBar(PixActivity.this, null, android.R.attr.progressBarStyleHorizontal); bar.setMax(1000); int p = (int) (24 * getResources().getDisplayMetrics().density); bar.setPadding(p, p, p, p); bar.setIndeterminate(total <= 0); box = new AlertDialog.Builder(PixActivity.this).setTitle(title).setView(bar).setCancelable(false).setNegativeButton("ביטול", (d, w) -> stop = true).show(); }, 500); }
        void add(long n) { done += n; long t = System.currentTimeMillis(); if (t - shown > 150 && total > 0) { shown = t; int v = (int) (done * 1000 / total); runOnUiThread(() -> { if (bar != null) bar.setProgress(v); }); } }
        void end() { over = true; runOnUiThread(() -> { if (box != null && !isDestroyed()) box.dismiss(); }); } }
    private boolean fetch(List<Doc> l) {
        List<Doc> todo = new ArrayList<>(); long sum = 0; for (Doc d : l) if (!d.to.exists() || d.size >= 0 && d.to.length() != d.size) { todo.add(d); sum += Math.max(0, d.size); } if (todo.isEmpty()) return true;
        if (sum + (64L << 20) > getFilesDir().getUsableSpace()) { say("אין די מקום פנוי במכשיר להעתקת הקבצים"); return false; }
        Wait w = new Wait("מעתיק קבצים"); w.total = sum; int bad = 0;
        try { for (Doc d : todo) { d.to.getParentFile().mkdirs(); File t = new File(d.to.getPath() + ".part"); try (InputStream i = getContentResolver().openInputStream(d.uri); OutputStream o = new FileOutputStream(t)) { if (i == null) throw new IOException(); pour(i, o, w); } catch (IOException | RuntimeException e) { t.delete(); if (w.stop) return false; bad++; continue; } if (d.time > 0) t.setLastModified(d.time); if (!t.renameTo(d.to)) bad++; } } finally { w.end(); }
        if (bad > 0) say(bad == 1 ? "קובץ אחד לא נקרא" : bad + " קבצים לא נקראו"); return bad < todo.size();
    }
    private static void pour(InputStream i, OutputStream o, Wait w) throws IOException { byte[] b = new byte[1 << 17]; for (int n; (n = i.read(b)) >= 0; ) { if (w != null) { if (w.stop) throw new IOException("stop"); w.add(n); } o.write(b, 0, n); } }
    private static byte[] slurp(InputStream i, int max) throws IOException { try (InputStream in = i) { ByteArrayOutputStream o = new ByteArrayOutputStream(); byte[] b = new byte[1 << 15]; for (int n; (n = in.read(b)) >= 0; ) { o.write(b, 0, n); if (o.size() > max) throw new IOException("too long"); } return o.toByteArray(); } }
    private static void wipe(File f) { File[] l = f.listFiles(); if (l != null) for (File x : l) wipe(x); f.delete(); }
    private static String hash(String s) { long h = 0xcbf29ce484222325L; for (byte b : s.getBytes(StandardCharsets.UTF_8)) h = (h ^ (b & 255)) * 0x100000001b3L; return Long.toHexString(h); }

    // ---------------------------------------------------------------- saving
    /** Moves a finished export to the place the user chose. Returns an error or null. */
    public String deliver(String path, boolean ok) {
        File f = new File(path); Uri t = targets.remove(path); boolean dir = t == null; if (dir) t = targets.remove(f.getParent()); if (t == null) return ok ? "המיקום שנבחר אינו זמין עוד" : null; ContentResolver r = getContentResolver();
        Wait w = null; try {
            if (!ok) { if (!dir) DocumentsContract.deleteDocument(r, t); return null; } w = new Wait("שומר את האלבום");
            if (!dir) { w.total = f.length(); try (InputStream i = new FileInputStream(f); OutputStream o = r.openOutputStream(t, "wt")) { pour(i, o, w); } opened.put(path, t); return null; }
            Uri d = DocumentsContract.createDocument(r, t, Document.MIME_TYPE_DIR, f.getName()); if (d == null) return "אין הרשאת כתיבה למיקום שנבחר"; File[] l = f.listFiles(); if (l == null) l = new File[0]; java.util.Arrays.sort(l); for (File x : l) w.total += x.length();
            for (File x : l) { Uri u = DocumentsContract.createDocument(r, d, x.getName().endsWith(".png") ? "image/png" : "image/jpeg", x.getName()); if (u == null) return "אין הרשאת כתיבה למיקום שנבחר"; try (InputStream i = new FileInputStream(x); OutputStream o = r.openOutputStream(u, "w")) { pour(i, o, w); } } opened.put(path, d); return null;
        } catch (Exception e) { return w != null && w.stop ? "הייצוא בוטל" : "השמירה נכשלה. בדקו שיש מקום פנוי במכשיר ושהמיקום זמין"; } finally { if (w != null) w.end(); wipe(f.getParentFile()); }
    }
    /** Shows a finished export in a suitable app. */
    public void reveal(String path) {
        Uri u = opened.get(path); if (u == null) return; boolean pdf = path.toLowerCase(Locale.ROOT).endsWith(".pdf");
        Intent i = new Intent(Intent.ACTION_VIEW).setDataAndType(u, pdf ? "application/pdf" : Document.MIME_TYPE_DIR).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION); runOnUiThread(() -> { try { startActivity(i); } catch (RuntimeException e) { say(pdf ? "לא נמצאה אפליקציה להצגת PDF. הקובץ נשמר במקום שבחרתם" : "התמונות נשמרו בתיקייה שבחרתם"); } });
    }

    // ---------------------------------------------------------------- network and secrets
    /** A request to Gemini. Answers with four digits of the status and then the body, or E1..E3 for a failure. */
    public byte[] google(String method, String path, String key, byte[] body) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL("https://generativelanguage.googleapis.com" + path).openConnection(); c.setRequestMethod(method); c.setConnectTimeout(15000); c.setReadTimeout(120000); c.setInstanceFollowRedirects(false); c.setUseCaches(false);
            c.setRequestProperty("x-goog-api-key", key); c.setRequestProperty("Content-Type", "application/json"); c.setRequestProperty("User-Agent", "PixAlbum"); if (body != null) { c.setDoOutput(true); c.setFixedLengthStreamingMode(body.length); try (OutputStream o = c.getOutputStream()) { o.write(body); } }
            int s = c.getResponseCode(); InputStream i = s >= 400 ? c.getErrorStream() : c.getInputStream(); byte[] b = i == null ? new byte[0] : slurp(i, 30_000_000); byte[] r = new byte[b.length + 4]; System.arraycopy(String.format(Locale.ROOT, "%04d", s).getBytes(StandardCharsets.US_ASCII), 0, r, 0, 4); System.arraycopy(b, 0, r, 4, b.length); return r;
        } catch (SocketTimeoutException e) { return "E1".getBytes(); } catch (SSLException e) { return "E3".getBytes(); } catch (IOException | RuntimeException e) { return "E2".getBytes(); } finally { if (c != null) c.disconnect(); }
    }
    private static SecretKey key() throws Exception {
        KeyStore k = KeyStore.getInstance("AndroidKeyStore"); k.load(null); SecretKey s = (SecretKey) k.getKey("pixalbum", null); if (s != null) return s;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore"); g.init(new KeyGenParameterSpec.Builder("pixalbum", KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()); return g.generateKey();
    }
    /** Encrypts or decrypts with a key that never leaves the phone's key store. Null when it fails. */
    public byte[] protect(byte[] s, boolean back) {
        try {
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding"); if (back) { if (s.length < 29) return null; c.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, s, 0, 12)); return c.doFinal(s, 12, s.length - 12); }
            c.init(Cipher.ENCRYPT_MODE, key()); byte[] iv = c.getIV(), b = c.doFinal(s), r = new byte[12 + b.length]; if (iv.length != 12) return null; System.arraycopy(iv, 0, r, 0, 12); System.arraycopy(b, 0, r, 12, b.length); return r;
        } catch (Exception e) { return null; }
    }
}
