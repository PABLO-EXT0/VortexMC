package space.vortexmc.android;

import android.app.ActivityManager;
import android.app.NativeActivity;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.os.SystemClock;
import android.provider.DocumentsContract;
import android.view.View;
import android.content.Intent;
import android.net.Uri;
import android.util.Log;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** NativeActivity host for the Slint android-activity entry point. */
public final class VortexActivity extends NativeActivity {
    private static final String TAG = "VortexLibrary";
    private static final int REQUEST_SKIN = 7103;
    private static final int REQUEST_LIBRARY_TREE = 7101;
    private static final int REQUEST_IMPORT_TREE = 7102;
    private static final ExecutorService LIBRARY_IO = Executors.newSingleThreadExecutor(r -> {
        Thread thread = new Thread(r, "vortex-library-io");
        thread.setDaemon(true);
        return thread;
    });

    static {
        System.loadLibrary("vortex_android");
    }

    private JSONObject pendingImportCommand;
    private static final int REQUEST_GAME = 7104;
    private java.util.function.BiConsumer<Long,Integer> checkpoint;
    private long openedAt;
    private long launchGraceUntil;
    private boolean horizonRunning;
    private String runningInstanceId = "";
    private Intent runningIntent;
    private String lastCrashLog = "";
    private final java.util.concurrent.atomic.AtomicBoolean mcVersionsSent = new java.util.concurrent.atomic.AtomicBoolean(false);
    private MicrosoftSignIn activeSignIn;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final Runnable processPoll = new Runnable() {
        @Override public void run() {
            if (isFinishing() || isDestroyed() || runningInstanceId.isEmpty()) return;
            checkRunningGameProcess();
            if (!runningInstanceId.isEmpty()) mainHandler.postDelayed(this, 1000L);
        }
    };
    private static final int REQUEST_MOD = 7105;
    private InstanceActions pendingMod;
    private static final int REQUEST_RESOURCES = 7106;
    private InstanceActions pendingResources;

    void pickResources(InstanceActions actions) {
        pendingResources = actions;
        try {
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    .putExtra(Intent.EXTRA_LOCAL_ONLY,true), REQUEST_RESOURCES);
        } catch (RuntimeException e) {
            pendingResources = null;
            sendError("Cannot open the Android folder picker.");
        }
    }

    void pickMod(InstanceActions actions) {
        pendingMod = actions;
        try {
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*").putExtra(Intent.EXTRA_LOCAL_ONLY, true), REQUEST_MOD);
        } catch (RuntimeException e) {
            pendingMod = null;
            sendError("Cannot open the Android file picker.");
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        MinecraftSession.initialize(this);
        AndroidUpdates.setListener(new AndroidUpdates.Listener() {
            @Override public void onStatus(String status) {
                try { sendLibraryResult(new JSONObject().put("update_status", status)); }
                catch (JSONException ignored) { }
            }
            @Override public void onDownloadProgress(String id, String title, String stage, String detail, float fraction, boolean openPanel, boolean done) {
                try {
                    sendLibraryResult(new JSONObject().put("prep", new JSONObject()
                            .put("id", id)
                            .put("title", title)
                            .put("stage", stage)
                            .put("detail", detail)
                            .put("fraction", fraction)
                            .put("open", openPanel)
                            .put("done", done)));
                } catch (JSONException ignored) { }
            }
            @Override public void onNotification(String id, String title, String body, String level, String actionLabel, String actionOp) {
                try {
                    sendLibraryResult(new JSONObject().put("notification", new JSONObject()
                            .put("id", id)
                            .put("title", title)
                            .put("body", body)
                            .put("level", level)
                            .put("action_label", actionLabel)
                            .put("action_op", actionOp)));
                } catch (JSONException ignored) { }
            }
        });
        if (!BuildConfig.DEBUG) AndroidUpdates.check(this);
        applyImmersiveMode();
    }

    @Override
    public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        if (level >= TRIM_MEMORY_UI_HIDDEN || level >= TRIM_MEMORY_RUNNING_LOW) {
            CatalogArtwork.clearCache();
        }
    }

    private void releaseLauncherMemoryForGame() {
        CatalogArtwork.clearCache();
        System.gc();
    }

    @Override
    protected void onResume() {
        super.onResume();
        applyImmersiveMode();
        if (!runningInstanceId.isEmpty()) checkRunningGameProcess();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) applyImmersiveMode();
    }

    private void applyImmersiveMode() {
        GameSettings.applyImmersive(this);
    }

    /** Entry point used by Rust JNI. This method only queues work or requests UI permission. */
    public void libraryCommand(String json) {
        final JSONObject command;
        try {
            if (json == null || json.length() > 64 * 1024) {
                sendError("Invalid library command");
                return;
            }
            command = new JSONObject(json);
        } catch (JSONException e) {
            sendError("Invalid library command JSON");
            return;
        }

        String op = command.optString("op", "");
        if ("skins".equals(op) && PlayerActions.handles(command.optString("action"))) {
            new PlayerActions(this, LIBRARY_IO, VortexActivity::sendLibraryResult, VortexActivity::skinError)
                    .start(command.optString("action"));
        } else if ("skins".equals(op)) {
            LIBRARY_IO.execute(() -> {
                try {
                    String action = command.optString("action");
                    if ("favorite".equals(action)) {
                        boolean added = LocalSkin.toggleFavorite(this);
                        runOnUiThread(() -> android.widget.Toast.makeText(this,
                                added ? "Added to favorites" : "Removed from favorites", android.widget.Toast.LENGTH_SHORT).show());
                        sendLibraryResult(new JSONObject());
                        return;
                    }
                    boolean favorites = "Favorites".equals(action);
                    java.util.List<java.io.File> files = LocalSkin.library(this, favorites);
                    if (files.isEmpty()) { skinError(favorites ? "No favorites yet. Select a skin and tap the heart." : "Import a PNG first."); return; }
                    String[] labels = new String[files.size()];
                    for (int i=0; i<files.size(); i++)
                        labels[i] = android.text.format.DateFormat.format("MMM d, yyyy  HH:mm",files.get(i).lastModified())
                                + "   ·   " + files.get(i).getName().substring(0,6);
                    runOnUiThread(() -> {
                        if (isFinishing() || isDestroyed()) return;
                        android.widget.ArrayAdapter<String> adapter = new android.widget.ArrayAdapter<String>(this,
                                android.R.layout.simple_list_item_1,labels) {
                            @Override public View getView(int pos,View recycled,android.view.ViewGroup parent) {
                                android.widget.TextView line=(android.widget.TextView)super.getView(pos,recycled,parent);
                                android.graphics.Bitmap skin=android.graphics.BitmapFactory.decodeFile(files.get(pos).getPath());
                                if (skin!=null && skin.getWidth()==64 && skin.getHeight()==64) {
                                    android.graphics.Bitmap face=android.graphics.Bitmap.createBitmap(skin,8,8,8,8);
                                    android.graphics.drawable.BitmapDrawable icon=new android.graphics.drawable.BitmapDrawable(
                                            getResources(),android.graphics.Bitmap.createScaledBitmap(face,64,64,false));
                                    icon.setBounds(0,0,64,64);
                                    line.setCompoundDrawables(icon,null,null,null);
                                    line.setCompoundDrawablePadding(18);
                                }
                                return line;
                            }
                        };
                        new android.app.AlertDialog.Builder(this).setTitle(favorites ? "Favorites" : "My skins")
                            .setAdapter(adapter,(d, index) -> LIBRARY_IO.execute(() -> {
                                try { sendLibraryResult(LocalSkin.save(this,Uri.fromFile(files.get(index)))); }
                                catch (Exception e) { skinError("Cannot open the selected skin."); }
                            })).setNegativeButton("Cancel",(d, i)->sendLibraryResult(new JSONObject()))
                            .setOnCancelListener(d -> sendLibraryResult(new JSONObject())).show();
                    });
                } catch (Exception failure) { skinError(safeMessage(failure)); }
            });
        } else if ("profile".equals(op)) {
            runOnUiThread(() -> {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://www.minecraft.net/msaprofile/mygames/editskin")));
                    sendLibraryResult(new JSONObject());
                } catch (RuntimeException e) { sendError("No browser available."); }
            });
        } else if ("pauseCatalog".equals(op)) {
            CatalogTransfer current = activeTransfer;
            if (current != null) current.pause();
        } else if ("cancel_prep".equals(op)) {
            Preparation current = preparation;
            if (current != null) current.cancel();
            AndroidUpdates.cancelDownload();
        } else if ("download_update".equals(op)) {
            AndroidUpdates.startDownload(this);
        } else if ("install_update".equals(op)) {
            AndroidUpdates.triggerInstall(this);
        } else if ("cancel_update".equals(op)) {
            AndroidUpdates.cancelDownload();
        } else if ("return_game".equals(op)) {
            runOnUiThread(this::returnToRunningGame);
        } else if ("stop".equals(op)) {
            runOnUiThread(this::stopRunningGame);
        } else if ("controls".equals(op)) {
            String instId = command.optString("id", "");
            runOnUiThread(() -> GameSettings.showSettingsDialog(this, null, instId.isEmpty() ? null : instId, null));
        } else if ("open_url".equals(op)) {
            String url = command.optString("url", "");
            if (url.startsWith("https://")) {
                runOnUiThread(() -> {
                    try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))); }
                    catch (RuntimeException e) { sendError("No browser available."); }
                });
            }
        } else if ("save_settings".equals(op)) {
            JSONObject cfg = command.optJSONObject("settings");
            if (cfg != null) {
                getSharedPreferences("vortex-ui-settings", MODE_PRIVATE)
                        .edit().putString("json", cfg.toString()).apply();
            }
        } else if ("android_settings".equals(op)) {
            String key = command.optString("key", "");
            if ("fps".equals(key) || "double_swipe".equals(key) || "gamepad_hide".equals(key)) {
                GameSettings.prefs(this).edit().putBoolean(key, command.optBoolean("value", true)).apply();
            } else if ("fps_bypass".equals(key)) {
                GameSettings.setFpsBypass(this, command.optBoolean("value", false));
            }
        } else if ("check_updates".equals(op)) {
            AndroidUpdates.checkStatus(this, msg -> {
                try { sendLibraryResult(new JSONObject().put("update_status", msg)); }
                catch (JSONException ignored) { }
            });
        } else if ("account_sign_in".equals(op)) {
            runOnUiThread(this::startAccountSignIn);
        } else if ("account_use_offline".equals(op)) {
            LIBRARY_IO.execute(() -> {
                MinecraftSession.useOffline();
                sendProfileSnapshot("Switched to Player (Offline).");
            });
        } else if ("account_use_microsoft".equals(op)) {
            LIBRARY_IO.execute(() -> {
                MinecraftSession.useMicrosoft();
                sendProfileSnapshot("Switched to Microsoft account.");
            });
        } else if ("account_sign_out".equals(op)) {
            LIBRARY_IO.execute(() -> {
                if (MinecraftSession.microsoftAccount() != null) {
                    MinecraftSession.signOut();
                    sendProfileSnapshot("Signed out Microsoft account. Switched to Player.");
                } else {
                    sendProfileSnapshot("Player is always active as the default offline account.");
                }
            });
        } else if ("logs_export".equals(op)) {
            String text = command.optString("text", lastCrashLog);
            boolean share = command.optBoolean("share", false);
            runOnUiThread(() -> AndroidInstanceOps.copyOrShareLogs(this, text, share));
        } else if ("search".equals(op) || "project".equals(op) || "install".equals(op)) {
            catalog(command);
        } else if ("list_versions".equals(op)) {
            boolean snapshots = command.optBoolean("snapshots", false);
            LIBRARY_IO.execute(() -> {
                try {
                    java.util.List<String> versions = MinecraftFiles.listAvailableVersions(
                            new File(getCacheDir(), "mojang-versions.json"), snapshots);
                    sendLibraryResult(new JSONObject().put("mc_versions", new org.json.JSONArray(versions)));
                    mcVersionsSent.set(true);
                } catch (Exception e) {
                    sendError(safeMessage(e));
                }
            });
        } else if ("servers_join".equals(op)) {
            LIBRARY_IO.execute(() -> {
                try {
                    Uri tree = currentLibraryTree();
                    if (tree == null) { sendError("Choose a library folder first"); return; }
                    String targetId = command.optString("id", "");
                    JSONObject list = SafInstanceLibrary.list(this, tree, targetId);
                    org.json.JSONArray items = list.getJSONArray("items");
                    JSONObject chosen = null;
                    for (int i = 0; i < items.length(); i++) {
                        JSONObject row = items.getJSONObject(i);
                        if ("horizon".equals(row.optString("loader"))) continue;
                        if (targetId.isEmpty() || targetId.equals(row.optString("id"))) { chosen = row; break; }
                        if (chosen == null) chosen = row;
                    }
                    if (chosen == null) { sendError("Create a Vanilla or Fabric instance first."); return; }
                    JSONObject launch = new JSONObject()
                            .put("op", "java")
                            .put("id", chosen.getString("id"))
                            .put("name", chosen.getString("name"))
                            .put("loader", chosen.getString("loader"))
                            .put("version", chosen.getString("version"))
                            .put("loader_version", chosen.optString("loader_version", ""))
                            .put("server", command.optString("address", ""));
                    runOnUiThread(() -> prepareGame(launch));
                } catch (Exception e) { sendError(safeMessage(e)); }
            });
        } else if ("java".equals(op) || "horizon".equals(op)) {
            runOnUiThread(() -> prepareGame(command));
        } else if ("skin".equals(op)) {
            runOnUiThread(() -> {
                try {
                    startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE).setType("image/png")
                        .putExtra(Intent.EXTRA_LOCAL_ONLY, true), REQUEST_SKIN);
                } catch (RuntimeException e) { skinError("Could not open the PNG picker."); }
            });
        } else if ("choose".equals(op)) {
            runOnUiThread(() -> launchTreePicker(REQUEST_LIBRARY_TREE));
        } else if ("import".equals(op)) {
            runOnUiThread(() -> {
                pendingImportCommand = command;
                launchTreePicker(REQUEST_IMPORT_TREE);
            });
        } else {
            LIBRARY_IO.execute(() -> runLibraryCommand(command));
        }
    }

    private static final java.util.concurrent.ThreadPoolExecutor SEARCH =
            new java.util.concurrent.ThreadPoolExecutor(1, 1, 30L, java.util.concurrent.TimeUnit.SECONDS,
                    new java.util.concurrent.ArrayBlockingQueue<>(1), new java.util.concurrent.ThreadPoolExecutor.DiscardOldestPolicy());

    private static void catalogReply(JSONObject command, JSONObject result) {
        try {
            result.put("seq", command.optInt("seq"));
            result.put("append", command.optInt("offset") > 0);
            result.put("project", command.optString("project"));
            sendLibraryResult(new JSONObject().put("catalog", result));
        } catch (JSONException ignored) { sendError("Could not read the catalog response."); }
    }

    private volatile CatalogTransfer activeTransfer;

    private void catalog(JSONObject command) {
        String op = command.optString("op");
        String project = command.optString("project");
        boolean curse = "CurseForge".equals(command.optString("source"));
        if ("search".equals(op)) {
            SEARCH.execute(() -> {
                try {
                    JSONObject results = curse ? AndroidCatalog.curseSearch(command) : AndroidCatalog.search(command);
                    org.json.JSONArray hits = results.optJSONArray("hits");
                    Uri tree = currentLibraryTree();
                    String id = command.optString("id");
                    java.io.File home = tree == null || id.isEmpty() ? null : GameHome.existing(this, tree, id);
                    if (hits != null) {
                        if (!curse) results.put("next", command.optInt("offset") + hits.length());
                        org.json.JSONArray visible = new org.json.JSONArray();
                        android.content.SharedPreferences installs = getSharedPreferences("modrinth-installs",MODE_PRIVATE);
                        for (int i=0; i<hits.length(); i++) {
                            JSONObject row = hits.getJSONObject(i);
                            String receipt = home == null ? "" : installs.getString(home.getPath()+"/"+row.optString("id"),"");
                            boolean installed = !receipt.isEmpty() && home.isDirectory() &&
                                    ("modpack".equals(receipt) || new java.io.File(home,receipt).isFile()
                                    || new java.io.File(home,receipt+".disabled").isFile());
                            if (installed || !command.optBoolean("installed")) visible.put(row.put("installed",installed));
                        }
                        results.put("hits",visible);
                    }
                    catalogReply(command, results);
                    CatalogArtwork.load(results.optJSONArray("hits"), art -> catalogReply(command,art));
                } catch (Exception failure) {
                    try { catalogReply(command, new JSONObject().put("error", "Search failed")); }
                    catch (JSONException ignored) { }
                }
            });
            return;
        }
        if ("project".equals(op)) {
            if (!curse && !project.matches("[a-zA-Z0-9]{1,64}")) return;
            Uri url = curse ? AndroidCatalog.curseProject(project,command.optString("content"),command.optString("query"))
                    : Uri.parse("https://modrinth.com/project/" + project);
            runOnUiThread(() -> {
                try { startActivity(new Intent(Intent.ACTION_VIEW, url)); }
                catch (RuntimeException e) { sendError("No browser available."); }
            });
            return;
        }
        runOnUiThread(() -> {
            if (isDestroyed() || isFinishing()) return;
            Uri tree = currentLibraryTree();
            String id = command.optString("id");
            Runnable cancel = () -> {
                try { catalogReply(command, new JSONObject().put("cancelled",true)); }
                catch(JSONException ignored) { }
            };
            if (tree == null || id.isEmpty() || !DocumentsContract.getTreeDocumentId(tree).equals(command.optString("folder"))) {
                cancel.run();
                android.widget.Toast.makeText(this,"Library changed. Select the project again.",android.widget.Toast.LENGTH_LONG).show();
                return;
            }
            new android.app.AlertDialog.Builder(this).setTitle("Install from Modrinth?")
                .setMessage("Install " + command.optString("title",project) + " in " + command.optString("instance") +
                        "? Mods run with launcher permissions. Install only projects you trust.")
                .setNegativeButton("Cancel", (d, which) -> cancel.run()).setOnCancelListener(d -> cancel.run())
                .setPositiveButton("Install", (d, which) -> LIBRARY_IO.execute(() -> {
                    JSONObject result = new JSONObject();
                    try {
                        if (!tree.equals(currentLibraryTree())) throw new java.io.IOException("Library changed. Select the instance again.");
                        org.json.JSONArray items = SafInstanceLibrary.list(this,tree,id).getJSONArray("items");
                        boolean found = false;
                        for (int i=0;i<items.length();i++) {
                            JSONObject row = items.getJSONObject(i);
                            if (!id.equals(row.getString("id"))) continue;
                            String contentName = command.getString("content");
                            String loaderName = row.getString("loader");
                            boolean loaderOk = !"Mods".equals(contentName)
                                    || "fabric".equals(loaderName)
                                    || "quilt".equals(loaderName)
                                    || "forge".equals(loaderName)
                                    || "neoforge".equals(loaderName)
                                    || "horizon".equals(loaderName);
                            found = row.getString("version").equals(command.getString("version")) && loaderOk;
                        }
                        if (!found || curse) throw new java.io.IOException("Choose a compatible instance.");
                        CatalogTransfer transfer = new CatalogTransfer((detail, done, total) -> {
                            try {
                                catalogReply(command, new JSONObject().put("detail",detail)
                                        .put("done",done).put("total",total));
                            } catch (JSONException ignored) { }
                        });
                        activeTransfer = transfer;
                        try {
                            AndroidCatalog.install(this, GameHome.stage(this,tree,id),command,transfer);
                        } finally { activeTransfer = null; }
                    } catch (CatalogTransfer.Paused stopped) {
                        try { result.put("paused",true); } catch (JSONException ignored) { }
                    } catch (Exception failure) {
                        try { result.put("error",safeMessage(failure)); } catch(JSONException ignored) { }
                    }
                    catalogReply(command,result);
                })).show();
        });
    }

    private void launchTreePicker(int requestCode) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        intent.putExtra(Intent.EXTRA_LOCAL_ONLY, true);
        // Android 12+ restricts the storage root. Start at a writable location
        // and let the user navigate anywhere permitted by the document picker.
        intent.putExtra(DocumentsContract.EXTRA_INITIAL_URI,
                DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", "primary:Documents"));
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_PREFIX_URI_PERMISSION);
        if (requestCode == REQUEST_LIBRARY_TREE) {
            intent.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        }
        try {
            startActivityForResult(intent, requestCode);
        } catch (RuntimeException e) {
            pendingImportCommand = null;
            sendError("Could not open the folder picker: " + safeMessage(e));
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQUEST_RESOURCES) {
            InstanceActions actions = pendingResources;
            pendingResources = null;
            if (actions != null) actions.resourcesPicked(resultCode == RESULT_OK && data != null ? data.getData() : null);
            else sendError("Instance changed. Choose the resource folder again.");
            return;
        }
        if (requestCode == REQUEST_MOD) {
            InstanceActions actions = pendingMod;
            pendingMod = null;
            if (actions != null) actions.picked(resultCode == RESULT_OK && data != null ? data.getData() : null);
            else sendError("Instance changed. Choose the mod again.");
            return;
        }
        if (requestCode == REQUEST_GAME) {
            java.util.function.BiConsumer<Long,Integer> save = checkpoint;
            checkpoint = null;
            long seconds = Math.max(0, android.os.SystemClock.elapsedRealtime() - openedAt) / 1000L;
            boolean clean = horizonRunning ? new java.io.File(getFilesDir(), HorizonLaunch.EXIT).delete() : resultCode == RESULT_OK;
            int status = clean ? 0 : data == null ? Integer.MIN_VALUE : data.getIntExtra("javaExit", Integer.MIN_VALUE);
            if (save != null) LIBRARY_IO.execute(() -> save.accept(seconds, status));
            if (horizonRunning) {
                horizonRunning = false;
                new java.io.File(getFilesDir(), HorizonLaunch.REQUEST).delete();
                if (clean) sendLibraryResult(new JSONObject());
                else sendError("Horizon closed unexpectedly. Local saves have been retained.");
                return;
            }
            if (resultCode != RESULT_OK) {
                int code = data == null ? 0 : data.getIntExtra("javaExit", 0);
                String reason = code == -2 ? "Not enough available memory to start Java."
                        : code == -4 ? "Java exited before displaying a frame."
                        : code == -103 ? "Could not load the Java launcher library."
                        : code == -110 ? "Could not load the Java virtual machine."
                        : code == -111 ? "Could not load the Java runtime library."
                        : code == -112 ? "Could not load the Java networking library."
                        : code == -1 ? "The game launch request expired."
                        : code == 0 ? "Game process closed unexpectedly."
                        : "Java stopped with code " + code + ".";
                sendError(reason + " Local saves have been retained.");
            }
            else sendLibraryResult(new JSONObject());
            return;
        }
        if (requestCode == REQUEST_SKIN) {
            if (resultCode != RESULT_OK || data == null || data.getData() == null) {
                sendLibraryResult(new JSONObject());
                return;
            }
            LIBRARY_IO.execute(() -> {
                try {
                    LocalSkin.setSlim(this, false);
                    sendLibraryResult(LocalSkin.save(this, data.getData()));
                }
                catch (Exception e) { skinError("Choose a valid 64 × 64 PNG."); }
            });
            return;
        }
        if (requestCode != REQUEST_LIBRARY_TREE && requestCode != REQUEST_IMPORT_TREE) return;
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            pendingImportCommand = null;
            sendError("Folder selection was cancelled");
            return;
        }
        Uri uri = data.getData();
        JSONObject command = pendingImportCommand;
        pendingImportCommand = null;
        LIBRARY_IO.execute(() -> {
            Uri previous = currentLibraryTree();
            int grants = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
            boolean acquired = false;
            try {
                if (requestCode == REQUEST_LIBRARY_TREE) {
                    if ((data.getFlags() & grants) != grants) {
                        throw new SecurityException("Choose a writable local game folder.");
                    }
                    getContentResolver().takePersistableUriPermission(uri, grants);
                    acquired = true;
                    JSONObject result = SafInstanceLibrary.list(this, uri, "");
                    if (result.has("error")) throw new IllegalStateException(result.getString("error"));
                    if (!getPreferences(MODE_PRIVATE).edit().putString("library_tree", uri.toString()).commit()) {
                        throw new IllegalStateException("Could not save the library location.");
                    }
                    if (previous != null && !uri.equals(previous)) releaseTreePermission(previous, grants);
                    sendLibraryResult(result);
                } else {
                    if (previous == null) throw new IllegalStateException("Choose a library folder first.");
                    if (uri.equals(previous)) throw new IllegalArgumentException("Select one instance to import.");
                    sendLibraryResult(SafInstanceLibrary.importFrom(this, previous, uri,
                            command != null ? command : new JSONObject()));
                }
            } catch (Exception e) {
                if (acquired && !uri.equals(previous)) releaseTreePermission(uri, grants);
                sendError(safeMessage(e));
            }
        });
    }

    Uri currentLibraryTree() {
        String value = getPreferences(MODE_PRIVATE).getString("library_tree", "");
        if (value == null || value.isEmpty()) return null;
        try {
            return Uri.parse(value);
        } catch (RuntimeException e) {
            return null;
        }
    }

    private boolean offline() {
        android.net.ConnectivityManager manager = getSystemService(android.net.ConnectivityManager.class);
        android.net.NetworkCapabilities network = manager.getNetworkCapabilities(manager.getActiveNetwork());
        return network == null || !network.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_VALIDATED);
    }

    private Preparation preparation;

    @Override protected void onDestroy() {
        mainHandler.removeCallbacks(processPoll);
        if (activeSignIn != null) { activeSignIn.cancel(); activeSignIn = null; }
        CatalogTransfer current = activeTransfer;
        if (current != null) current.pause();
        if (preparation != null) {
            preparation.close();
            preparation = null;
        }
        super.onDestroy();
    }

    private void startAccountSignIn() {
        if (!MicrosoftSignIn.enabled()) {
            sendError("Microsoft sign-in is disabled in this build.");
            return;
        }
        if (activeSignIn != null) activeSignIn.cancel();
        activeSignIn = new MicrosoftSignIn(this,
                () -> sendProfileSnapshot("Microsoft account verified."),
                () -> sendProfileSnapshot("Sign-in cancelled."));
        activeSignIn.start();
    }

    private void sendProfileSnapshot(String msg) {
        MinecraftSession session = MinecraftSession.forPlay();
        MinecraftSession ms = MinecraftSession.microsoftAccount();
        try {
            JSONObject out = new JSONObject()
                    .put("profile_name", session == null ? "" : session.name)
                    .put("profile_status", session == null
                            ? (MicrosoftSignIn.enabled() ? "Sign in from the Account menu to verify." : "Microsoft sign-in is disabled.")
                            : (session.offlineOnly() ? "Offline profile saved on this device." : "Minecraft Java ownership verified."))
                    .put("ms_account_name", ms == null ? "" : ms.name);
            if (msg != null && !msg.isEmpty()) out.put("message", msg);
            sendLibraryResult(out);
        } catch (JSONException ignored) { }
    }

    private void returnToRunningGame() {
        if (runningIntent == null || runningInstanceId.isEmpty()) return;
        try {
            Intent resume = new Intent(runningIntent)
                    .addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT | Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(resume);
        } catch (RuntimeException e) {
            sendError("Could not return to the running game window.");
        }
    }

    private void stopRunningGame() {
        String targetSuffix = horizonRunning ? ":horizon" : ":game";
        ActivityManager am = getSystemService(ActivityManager.class);
        if (am != null && am.getRunningAppProcesses() != null) {
            String prefix = getPackageName() + targetSuffix;
            for (ActivityManager.RunningAppProcessInfo proc : am.getRunningAppProcesses()) {
                if (prefix.equals(proc.processName)) {
                    Process.killProcess(proc.pid);
                }
            }
        }
        onGameProcessFinished(true, 0, "");
    }

    private boolean isGameProcessAlive() {
        ActivityManager am = getSystemService(ActivityManager.class);
        if (am == null || am.getRunningAppProcesses() == null) return false;
        String target = getPackageName() + (horizonRunning ? ":horizon" : ":game");
        for (ActivityManager.RunningAppProcessInfo proc : am.getRunningAppProcesses()) {
            if (target.equals(proc.processName)) return true;
        }
        return false;
    }

    private void checkRunningGameProcess() {
        if (runningInstanceId.isEmpty()) return;
        if (SystemClock.uptimeMillis() < launchGraceUntil) return;
        if (isGameProcessAlive()) return;
        boolean clean;
        int code;
        String logTail = "";
        if (horizonRunning) {
            clean = new File(getFilesDir(), HorizonLaunch.EXIT).delete();
            code = clean ? 0 : Integer.MIN_VALUE;
            new File(getFilesDir(), HorizonLaunch.REQUEST).delete();
        } else {
            File exitFile = new File(getFilesDir(), "java-exit.json");
            if (exitFile.isFile()) {
                try {
                    JSONObject obj = new JSONObject(new String(Files.readAllBytes(exitFile.toPath()), StandardCharsets.UTF_8));
                    clean = obj.optBoolean("clean", false);
                    code = obj.optInt("code", -1);
                    logTail = obj.optString("log", "");
                } catch (Exception e) {
                    clean = false; code = 0;
                }
                exitFile.delete();
            } else {
                clean = false;
                code = 0;
            }
        }
        onGameProcessFinished(clean, code, logTail);
    }

    private void onGameProcessFinished(boolean clean, int status, String logTail) {
        mainHandler.removeCallbacks(processPoll);
        String endedId = runningInstanceId;
        boolean wasHorizon = horizonRunning;
        java.util.function.BiConsumer<Long, Integer> save = checkpoint;
        checkpoint = null;
        horizonRunning = false;
        runningInstanceId = "";
        runningIntent = null;
        if (!endedId.isEmpty()) {
            try { sendLibraryResult(new JSONObject().put("running_id", "")); }
            catch (JSONException ignored) { }
        }
        long seconds = Math.max(0, SystemClock.elapsedRealtime() - openedAt) / 1000L;
        if (save != null) LIBRARY_IO.execute(() -> save.accept(seconds, status));
        if (!clean && !endedId.isEmpty()) {
            String reason = wasHorizon ? "Horizon closed unexpectedly."
                    : status == -2 ? "Not enough available memory to start Java."
                    : status == -4 ? "Java exited before displaying a frame."
                    : status == -1 ? "The game launch request expired."
                    : status == 0 ? "Game process closed unexpectedly."
                    : "Java stopped with exit code " + status + ".";
            if (logTail != null && !logTail.isEmpty()) lastCrashLog = logTail;
            try {
                sendLibraryResult(new JSONObject()
                        .put("error", reason + " Local saves have been retained.")
                        .put("notification", new JSONObject()
                                .put("id", "crash-" + System.currentTimeMillis())
                                .put("title", wasHorizon ? "Horizon crashed" : "Game crashed (code " + status + ")")
                                .put("body", reason)
                                .put("level", "error")
                                .put("instance_id", endedId)
                                .put("crash_log", lastCrashLog)));
            } catch (JSONException ignored) { }
        } else {
            sendLibraryResult(new JSONObject());
        }
    }

    private boolean endPreparation(Preparation progress) {
        if (preparation != progress || isDestroyed() || isFinishing()) return false;
        boolean cancelled = progress.cancelled();
        preparation = null;
        progress.close();
        if (cancelled) sendError("Preparation cancelled. Verified files kept.");
        return !cancelled;
    }

    private void prepareGame(JSONObject command) {
        if (!runningInstanceId.isEmpty() && runningInstanceId.equals(command.optString("id"))) {
            returnToRunningGame();
            return;
        }
        if (isDestroyed() || isFinishing()) return;
        if (preparation != null) {
            try {
                sendLibraryResult(new JSONObject().put("prep", new JSONObject().put("open", true)));
            } catch (JSONException ignored) { }
            return;
        }
        Uri tree = currentLibraryTree();
        if (tree == null) {
            sendError("Choose a library folder first");
            runOnUiThread(() -> {
                android.widget.Toast.makeText(this, "Choose a library folder first.", android.widget.Toast.LENGTH_SHORT).show();
                launchTreePicker(REQUEST_LIBRARY_TREE);
            });
            return;
        }
        String prepTitle = command.optString("name", command.optString("id", "Preparing game"));
        String prepId = command.optString("id", "prep");
        Preparation progress = new Preparation(this, new Preparation.Listener() {
            private long lastEmitMs;
            @Override public void onProgress(String stage, String detail, float fraction) {
                long now = SystemClock.uptimeMillis();
                if (now - lastEmitMs < 150L && fraction > 0f && fraction < 0.99f) return;
                lastEmitMs = now;
                try {
                    sendLibraryResult(new JSONObject().put("prep", new JSONObject()
                            .put("id", prepId)
                            .put("title", prepTitle)
                            .put("stage", stage)
                            .put("detail", detail)
                            .put("fraction", fraction)
                            .put("done", false)));
                } catch (JSONException ignored) { }
            }
            @Override public void onDone() {
                try { sendLibraryResult(new JSONObject().put("prep", new JSONObject().put("done", true))); }
                catch (JSONException ignored) { }
            }
        });
        preparation = progress;
        progress.stage("Preparing " + prepTitle + "…");
        LIBRARY_IO.execute(() -> {
            try {
                progress.check();
                boolean x86 = "x86_64".equals(android.os.Build.SUPPORTED_ABIS[0]);
                MinecraftSession session = MinecraftSession.forPlay();
                boolean noNetwork = offline();
                boolean needsOfflineAccess = session != null && (session.offlineOnly() || noNetwork);
                if (needsOfflineAccess && !MinecraftSession.canPlayOffline(session)) {
                    throw new java.io.IOException("Offline play is locked. Connect and verify ownership first.");
                }
                boolean cachedOnly = MinecraftSession.shouldUseCacheOnly(session, noNetwork);
                boolean horizon = "horizon".equals(command.optString("op"));
                if (horizon && session == null) throw new java.io.IOException("Verify Minecraft ownership before opening Horizon.");
                String loader = command.optString("loader", "vanilla");
                boolean fabric = "fabric".equals(loader) || "quilt".equals(loader);
                String version = command.optString("version", MinecraftFiles.VERSION);
                if (session == null) {
                    progress.stage("Preparing Java " + JavaSetup.normalizeJavaMajor(21) + " & " + loader + "…");
                    JavaSetup.prepareRuntime(new java.io.File(getFilesDir(), "runtime"), command, 21, x86, cachedOnly);
                    progress.check();
                    runOnUiThread(() -> { if (endPreparation(progress)) checkRuntime(fabric); });
                    return;
                }
                progress.stage("Opening instance…");
                String id = command.getString("id");
                String serverAddr = command.optString("server", "");
                java.io.File home = GameHome.stage(this, tree, id);
                progress.check();
                Intent game;
                if (horizon) {
                    HorizonSetup.prepare(this, home, version, session, cachedOnly, progress);
                    progress.check();
                    progress.stage("Opening Horizon…");
                    game = HorizonLaunch.request(this, session, home, version, id);
                } else {
                    progress.stage("Checking " + version + " files…");
                    java.io.File client = new java.io.File(getFilesDir(), "java-client");
                    MinecraftFiles.Installation files = cachedOnly
                            ? MinecraftFiles.cached(client, version, session, progress)
                            : MinecraftFiles.install(client, version, progress);
                    progress.check();
                    progress.stage("Preparing Java " + JavaSetup.normalizeJavaMajor(files.javaMajor) + " & " + loader + "…");
                    JavaSetup.PreparedRuntime runtime = JavaSetup.prepareRuntime(
                            new java.io.File(getFilesDir(), "runtime"), command, files.javaMajor, x86, cachedOnly);
                    progress.check();
                    progress.stage("Starting Java…");
                    LocalSkin.applyToJavaHome(this, home);
                    GameSettings.applyFpsToOptions(this, id, home, false);
                    game = JavaGameActivity.request(this, session, home, files, runtime, version, id, serverAddr);
                }
                runOnUiThread(() -> {
                    if (!endPreparation(progress) || MinecraftSession.forPlay() != session) {
                        if (horizon) new java.io.File(getFilesDir(), HorizonLaunch.REQUEST).delete();
                        if (MinecraftSession.forPlay() != session) sendError("Account changed. Open the instance again.");
                        return;
                    }
                    new File(getFilesDir(), "java-exit.json").delete();
                    horizonRunning = horizon;
                    runningInstanceId = id;
                    openedAt = SystemClock.elapsedRealtime();
                    launchGraceUntil = openedAt + 3500L;
                    long launchTime = System.currentTimeMillis();
                    checkpoint = (seconds, status) -> {
                        int reason = status == Integer.MIN_VALUE ? SessionHistory.systemReason(this, horizon, launchTime) : 0;
                        SessionHistory.record(home, seconds, status, horizon, reason);
                        if (status == 0 && tree.equals(currentLibraryTree()))
                            sendLibraryResult(SafInstanceLibrary.list(this, tree, id));
                        if (!new java.io.File(home, "saves").isDirectory()) return;
                        try { GameHome.archive(this, tree, id, home); }
                        catch (Exception error) { sendError("Could not export saves. Your local copy is safe."); }
                    };
                    game.addFlags(Intent.FLAG_ACTIVITY_NEW_DOCUMENT | Intent.FLAG_ACTIVITY_MULTIPLE_TASK);
                    runningIntent = game;
                    try {
                        releaseLauncherMemoryForGame();
                        startActivity(game);
                        try { sendLibraryResult(new JSONObject().put("running_id", id)); } catch (JSONException ignored) { }
                        mainHandler.removeCallbacks(processPoll);
                        mainHandler.postDelayed(processPoll, 1000L);
                    } catch (RuntimeException error) {
                        if (horizon) new java.io.File(getFilesDir(), HorizonLaunch.REQUEST).delete();
                        horizonRunning = false;
                        runningInstanceId = "";
                        runningIntent = null;
                        checkpoint = null;
                        sendError("Unable to open the game window.");
                    }
                });
            } catch (Exception e) {
                runOnUiThread(() -> {
                    if (!endPreparation(progress)) return;
                    String reason = safeMessage(e);
                    try {
                        sendLibraryResult(new JSONObject()
                                .put("error", reason)
                                .put("notification", new JSONObject()
                                        .put("id", "prep-err-" + System.currentTimeMillis())
                                        .put("title", "Could not prepare " + prepTitle)
                                        .put("body", reason)
                                        .put("level", "error")));
                    } catch (JSONException ignored) { }
                });
            }
        });
    }

    private void runLibraryCommand(JSONObject command) {
        try {
            String op = command.optString("op", "");
            Uri tree = currentLibraryTree();
            if ("list".equals(op)) {
                JSONObject list = tree == null
                        ? SafInstanceLibrary.emptyList()
                        : SafInstanceLibrary.list(this, tree, command.optString("id", ""));
                try {
                    JSONObject skin = LocalSkin.load(this);
                    if (skin.has("skin_front")) list.put("skin_front", skin.get("skin_front")).put("skin_back", skin.get("skin_back"));
                    list.put("running_id", runningInstanceId);
                    list.put("trash", AndroidTrash.list(this).getJSONObject("trash"));
                    list.put("servers", AndroidServers.list(this).getJSONObject("servers"));
                    list.put("settings", loadUiSettings());
                    list.put("storage_stats", computeStorageStats(tree));
                } catch (Exception e) { list.put("skin_error", "Import the PNG again to restore your preview."); }
                sendLibraryResult(list);
                if (mcVersionsSent.compareAndSet(false, true)) {
                    LIBRARY_IO.execute(() -> refreshMcVersions(false));
                }
            } else if ("skin_gallery".equals(op)) {
                sendLibraryResult(new JSONObject().put("skin_gallery",
                        buildSkinGallery(command.optString("section", "Catalog"), command.optInt("offset", 0))));
            } else if ("skin_pick".equals(op)) {
                handleSkinPick(command.optString("section", ""), command.optString("id", ""));
            } else if ("storage_stats".equals(op)) {
                sendLibraryResult(new JSONObject().put("storage_stats", computeStorageStats(tree)));
            } else if ("clear_caches".equals(op)) {
                long cleared = deleteDirBytes(getCacheDir());
                getCacheDir().mkdirs();
                sendLibraryResult(new JSONObject()
                        .put("storage_stats", computeStorageStats(tree))
                        .put("security_status", "Cleared " + formatBytes(cleared) + " of cached files."));
            } else if ("trash_list".equals(op)) {
                sendLibraryResult(AndroidTrash.list(this));
            } else if ("trash_purge".equals(op)) {
                sendLibraryResult(AndroidTrash.purge(this, command.getString("id")));
            } else if ("trash_empty".equals(op)) {
                sendLibraryResult(AndroidTrash.empty(this));
            } else if ("servers_list".equals(op)) {
                sendLibraryResult(AndroidServers.list(this));
            } else if ("servers_add".equals(op)) {
                sendLibraryResult(AndroidServers.add(this, command.optString("name", ""), command.getString("address")));
            } else if ("servers_remove".equals(op)) {
                sendLibraryResult(AndroidServers.remove(this, command.getString("id")));
            } else if ("servers_ping".equals(op)) {
                sendLibraryResult(AndroidServers.pingAll(this));
            } else if ("logs_fetch".equals(op) || "view_crash_log".equals(op)) {
                sendLibraryResult(AndroidInstanceOps.collectLogs(this, tree,
                        command.optString("source", "launcher"), command.optString("id", ""), lastCrashLog));
            } else if (tree == null) {
                sendError("Choose a library folder first");
            } else if ("manage".equals(op) || "resources".equals(op)) {
                String id = command.getString("id");
                org.json.JSONArray items = SafInstanceLibrary.list(this, tree, id).getJSONArray("items");
                InstanceActions actions = new InstanceActions(this, tree, id, items, LIBRARY_IO,
                        VortexActivity::sendLibraryResult, VortexActivity::sendError);
                runOnUiThread(() -> { if ("resources".equals(op)) actions.pickResources(); else actions.show(); });
            } else if ("create".equals(op)) {
                sendLibraryResult(SafInstanceLibrary.create(this, tree, command));
            } else if ("duplicate".equals(op)) {
                sendLibraryResult(SafInstanceLibrary.duplicate(this, tree, command));
            } else if ("trash_instance".equals(op)) {
                sendLibraryResult(AndroidTrash.moveToTrash(this, tree, command.getString("id")));
            } else if ("trash_restore".equals(op)) {
                sendLibraryResult(AndroidTrash.restore(this, tree, command.getString("id")));
            } else if ("instance_detail".equals(op)) {
                sendLibraryResult(AndroidInstanceOps.inspect(this, tree, command.getString("id")));
            } else if ("instance_toggle_item".equals(op)) {
                sendLibraryResult(AndroidInstanceOps.toggleItem(this, tree,
                        command.getString("id"), command.getString("tab"), command.getString("file")));
            } else if ("instance_remove_item".equals(op)) {
                sendLibraryResult(AndroidInstanceOps.removeItem(this, tree,
                        command.getString("id"), command.getString("tab"), command.getString("file")));
            } else if ("backup_world".equals(op)) {
                sendLibraryResult(AndroidInstanceOps.backupWorlds(this, tree, command.getString("id")));
            } else {
                sendError("Unknown library operation");
            }
        } catch (Exception e) {
            sendError(safeMessage(e));
        }
    }

    private void refreshMcVersions(boolean includeSnapshots) {
        try {
            java.util.List<String> versions = MinecraftFiles.listAvailableVersions(
                    new File(getCacheDir(), "mojang-versions.json"), includeSnapshots);
            if (!versions.isEmpty()) {
                sendLibraryResult(new JSONObject().put("mc_versions", new org.json.JSONArray(versions)));
            }
        } catch (Exception ignored) { }
    }

    private JSONObject loadUiSettings() {
        JSONObject obj = new JSONObject();
        try {
            String raw = getSharedPreferences("vortex-ui-settings", MODE_PRIVATE).getString("json", "");
            if (!raw.isEmpty()) obj = new JSONObject(raw);
            obj.put("android_fps", GameSettings.isFpsShown(this));
            obj.put("android_fps_bypass", GameSettings.isFpsBypass(this));
            obj.put("android_double_swipe", GameSettings.isDoubleSwipeGuard(this));
            obj.put("android_gamepad_hide", GameSettings.isGamepadAutoHide(this));
        } catch (Exception ignored) { }
        return obj;
    }

    private JSONObject buildSkinGallery(String section, int offset) {
        try {
            if ("Catalog".equals(section)) {
                return PlayerContent.catalogWithPreviews(this, Math.max(0, offset));
            }
            if ("Capes".equals(section)) {
                return LocalSkin.localCapesGallery(this);
            }
            boolean favorites = "Favorites".equals(section);
            java.util.List<File> files = LocalSkin.library(this, favorites);
            org.json.JSONArray items = new org.json.JSONArray();
            for (File f : files) {
                byte[] bytes = Files.readAllBytes(f.toPath());
                int[] px = LocalSkin.previewFrontBytes(bytes);
                String sha = f.getName().endsWith(".png")
                        ? f.getName().substring(0, f.getName().length() - 4)
                        : f.getName();
                String shortHash = sha.length() >= 6 ? sha.substring(0, 6) : sha;
                String dateLabel = android.text.format.DateFormat.format("MMM d · HH:mm", f.lastModified()).toString();
                items.put(new JSONObject()
                        .put("id", sha)
                        .put("name", "Skin " + shortHash)
                        .put("meta", dateLabel)
                        .put("fav", LocalSkin.isFavorite(this, sha))
                        .put("equipped", false)
                        .put("pixels", PlayerContent.toPixelArray(px)));
            }
            String emptyMsg = favorites
                    ? "No favorites yet. Tap a skin and press Favorite."
                    : "No saved skins yet. Pick one from Catalog or Import PNG.";
            return new JSONObject()
                    .put("section", favorites ? "Favorites" : "My skins")
                    .put("offset", 0)
                    .put("has_more", false)
                    .put("note", items.length() == 0 ? emptyMsg : items.length() + " saved locally")
                    .put("items", items);
        } catch (Exception e) {
            try {
                return new JSONObject()
                        .put("section", section)
                        .put("offset", 0)
                        .put("has_more", false)
                        .put("note", "Could not load " + section + ".")
                        .put("items", new org.json.JSONArray());
            } catch (JSONException ignored) {
                return new JSONObject();
            }
        }
    }

    private void handleSkinPick(String section, String id) {
        try {
            if ("Capes".equals(section)) {
                boolean equipped = LocalSkin.equipLocalCape(this, id);
                JSONObject reply = LocalSkin.load(this);
                reply.put("skin_gallery", LocalSkin.localCapesGallery(this));
                sendLibraryResult(reply);
                runOnUiThread(() -> android.widget.Toast.makeText(this,
                        equipped ? "Local cape applied to all instances" : "Cape removed",
                        android.widget.Toast.LENGTH_SHORT).show());
                return;
            }
            if ("Catalog".equals(section)) {
                JSONObject preview = PlayerContent.preview(this, id);
                preview.put("skin_selected_id", id);
                sendLibraryResult(preview);
                return;
            }
            if (!id.matches("[0-9a-f]{64}")) {
                skinError("Invalid saved skin ID.");
                return;
            }
            File target = new File(new File(getFilesDir(), "skin-library"), id + ".png");
            if (!target.isFile()) {
                skinError("Saved skin file not found.");
                return;
            }
            JSONObject preview = LocalSkin.save(this, Uri.fromFile(target));
            preview.put("skin_selected_id", id);
            sendLibraryResult(preview);
        } catch (Exception e) {
            skinError("Cannot preview this skin.");
        }
    }

    private JSONObject computeStorageStats(Uri tree) {
        JSONObject out = new JSONObject();
        try {
            File filesDir = getFilesDir();
            android.os.StatFs stat = new android.os.StatFs(filesDir.getPath());
            long totalDisk = stat.getTotalBytes();
            long freeDisk = stat.getAvailableBytes();
            long runtimeBytes = dirSize(new File(filesDir, "runtime"));
            long homesBytes = dirSize(new File(filesDir, "game-homes"));
            long trashBytes = dirSize(new File(filesDir, "trash-vault"));
            long backupsBytes = 0L;
            long worldsBytes = 0L;
            long shotsBytes = 0L;
            File homesRoot = new File(filesDir, "game-homes");
            File[] owners = homesRoot.listFiles();
            if (owners != null) {
                for (File o : owners) {
                    File[] insts = o.listFiles();
                    if (insts == null) continue;
                    for (File inst : insts) {
                        worldsBytes += dirSize(new File(inst, "saves"));
                        shotsBytes += dirSize(new File(inst, "screenshots"));
                        backupsBytes += dirSize(new File(inst, "backups"));
                    }
                }
            }
            long instBytes = Math.max(0L, homesBytes - worldsBytes - shotsBytes - backupsBytes) + (tree != null ? 0L : 0L);
            long usedTotal = homesBytes + runtimeBytes + trashBytes + dirSize(new File(filesDir, "skin-library"));
            double denom = Math.max(1.0, (double) usedTotal);

            org.json.JSONArray jNames = new org.json.JSONArray();
            org.json.JSONArray jSubs = new org.json.JSONArray();
            File rtDir = new File(filesDir, "runtime");
            File[] rtChildren = rtDir.listFiles();
            if (rtChildren != null) {
                for (File c : rtChildren) {
                    if (c.isDirectory() && !"libraries".equals(c.getName())) {
                        jNames.put(c.getName().startsWith("java21") ? "OpenJDK 21 (ARM64)" : c.getName());
                        jSubs.put(formatBytes(dirSize(c)) + " · " + c.getPath());
                    }
                }
            }

            out.put("used", formatBytes(usedTotal))
               .put("free", formatBytes(freeDisk))
               .put("fill", totalDisk > 0 ? (float) ((double) (totalDisk - freeDisk) / (double) totalDisk) : 0f)
               .put("data_folder", tree != null ? "SAF Folder + " + filesDir.getPath() : filesDir.getPath())
               .put("instances", formatBytes(instBytes))
               .put("worlds", formatBytes(worldsBytes))
               .put("backups", formatBytes(backupsBytes))
               .put("java", formatBytes(runtimeBytes))
               .put("trash", formatBytes(trashBytes))
               .put("screenshots", formatBytes(shotsBytes))
               .put("instances_fill", (float) (instBytes / denom))
               .put("worlds_fill", (float) (worldsBytes / denom))
               .put("backups_fill", (float) (backupsBytes / denom))
               .put("java_fill", (float) (runtimeBytes / denom))
               .put("trash_fill", (float) (trashBytes / denom))
               .put("screenshots_fill", (float) (shotsBytes / denom))
               .put("java_names", jNames)
               .put("java_subs", jSubs);
        } catch (Exception ignored) { }
        return out;
    }

    private static long dirSize(File root) {
        if (root == null || !root.exists()) return 0L;
        if (root.isFile()) return root.length();
        long sum = 0L;
        File[] children = root.listFiles();
        if (children != null) {
            for (File c : children) {
                if (!Files.isSymbolicLink(c.toPath())) sum += dirSize(c);
            }
        }
        return sum;
    }

    private static long deleteDirBytes(File root) {
        if (root == null || !root.exists() || Files.isSymbolicLink(root.toPath())) return 0L;
        if (root.isFile()) { long len = root.length(); root.delete(); return len; }
        long sum = 0L;
        File[] children = root.listFiles();
        if (children != null) {
            for (File c : children) sum += deleteDirBytes(c);
        }
        root.delete();
        return sum;
    }

    private static String formatBytes(long bytes) {
        if (bytes < 1024L) return bytes + " B";
        if (bytes < 1024L * 1024L) return String.format(java.util.Locale.ROOT, "%.1f KiB", bytes / 1024.0);
        if (bytes < 1024L * 1024L * 1024L) return String.format(java.util.Locale.ROOT, "%.1f MiB", bytes / (1024.0 * 1024.0));
        return String.format(java.util.Locale.ROOT, "%.2f GiB", bytes / (1024.0 * 1024.0 * 1024.0));
    }

    private static void skinError(String text) {
        try { sendLibraryResult(new JSONObject().put("skin_error", text)); }
        catch (JSONException ignored) { sendError(text); }
    }

    private void checkRuntime(boolean fabric) {
        android.os.Handler handler = new android.os.Handler(getMainLooper());
        android.os.ResultReceiver receiver = new android.os.ResultReceiver(handler) {
            private boolean finished;
            @Override protected void onReceiveResult(int code, Bundle result) {
                if (finished || isDestroyed()) return;
                finished = true;
                String text = code == JavaRuntimeService.RESULT_OK
                    ? result.getString("message") + (MicrosoftSignIn.enabled() ? " Playing requires a verified Minecraft account. Reopen the launcher and choose Microsoft sign-in." : " Playing requires a verified Minecraft account. Microsoft sign-in is disabled for this build.")
                    : result == null ? "Java startup timed out." : result.getString("message", "Java startup failed.");
                sendError(text);
                new android.app.AlertDialog.Builder(VortexActivity.this)
                    .setTitle("Java runtime check").setMessage(text).setPositiveButton("OK", null).show();
            }
        };
        try {
            startService(JavaRuntimeService.smokeIntent(this,receiver,fabric));
            handler.postDelayed(() -> receiver.send(JavaRuntimeService.RESULT_ERROR,null),45000);
        } catch (RuntimeException e) { sendError("Unable to start Java."); }
    }

    private static String safeMessage(Exception e) {
        String message = e.getMessage();
        return message == null || message.trim().isEmpty() ? "Library operation failed" : message;
    }

    private void releaseTreePermission(Uri uri, int flags) {
        try {
            getContentResolver().releasePersistableUriPermission(uri, flags);
        } catch (SecurityException ignored) {
            // Only a previous or rejected folder grant is being retired.
        }
    }

    private static void sendError(String error) {
        JSONObject result = new JSONObject();
        try {
            result.put("error", error);
        } catch (JSONException ignored) {
        }
        sendLibraryResult(result);
    }

    private static void sendLibraryResult(JSONObject result) {
        try {
            if (result.has("items")) {
                MinecraftSession session = MinecraftSession.forPlay();
                MinecraftSession ms = MinecraftSession.microsoftAccount();
                try {
                    result.put("profile_name", session == null ? "" : session.name);
                    result.put("profile_status", session == null
                            ? (MicrosoftSignIn.enabled() ? "Sign in from the launch screen to verify your account." : "Microsoft sign-in is disabled for this build.")
                            : (session.offlineOnly() ? "Offline profile saved on this device." : "Minecraft Java ownership verified."));
                    result.put("ms_account_name", ms == null ? "" : ms.name);
                } catch (JSONException ignored) { }
            }
            libraryResult(result.toString());
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "Rust libraryResult callback is not linked", e);
        }
    }

    private static native void libraryResult(String json);
}
