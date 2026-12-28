package space.vortexmc.android;

import android.app.NativeActivity;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.view.View;
import android.content.Intent;
import android.net.Uri;
import android.util.Log;
import org.json.JSONException;
import org.json.JSONObject;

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
    private boolean horizonRunning;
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
        if (!BuildConfig.DEBUG) AndroidUpdates.check(this);
        applyImmersiveMode();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) applyImmersiveMode();
    }

    private void applyImmersiveMode() {
        getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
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
        } else if ("search".equals(op) || "project".equals(op) || "install".equals(op)) {
            catalog(command);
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
                            found = row.getString("version").equals(command.getString("version"))
                                    && !"horizon".equals(row.getString("loader"))
                                    && (!"Mods".equals(command.getString("content")) || "fabric".equals(row.getString("loader")));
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
                try { sendLibraryResult(LocalSkin.save(this, data.getData())); }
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
        CatalogTransfer current = activeTransfer;
        if (current != null) current.pause();
        if (preparation != null) {
            preparation.close();
            preparation = null;
        }
        super.onDestroy();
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
        if (preparation != null || isDestroyed() || isFinishing()) return;
        Uri tree = currentLibraryTree();
        if (tree == null) { sendError("Choose a library folder first"); return; }
        Preparation progress = new Preparation(this);
        preparation = progress;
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
                if (!horizon) JavaSetup.prepare(new java.io.File(getFilesDir(), "runtime"), command, x86, cachedOnly);
                progress.check();
                boolean fabric = "fabric".equals(command.optString("loader"));
                if (session == null) {
                    runOnUiThread(() -> { if (endPreparation(progress)) checkRuntime(fabric); });
                    return;
                }
                progress.stage("Opening instance…");
                String id = command.getString("id");
                java.io.File home = GameHome.stage(this, tree, id);
                progress.check();
                Intent game;
                if (horizon) {
                    HorizonSetup.prepare(this,home,command.getString("version"),session,cachedOnly,progress);
                    progress.check();
                    progress.stage("Opening Horizon…");
                    game = HorizonLaunch.request(this, session, home, command.getString("version"));
                } else {
                    progress.stage("Checking game files…");
                    java.io.File client = new java.io.File(getFilesDir(), "java-client");
                    MinecraftFiles.Installation files = cachedOnly
                            ? MinecraftFiles.cached(client, session, progress) : MinecraftFiles.install(client, progress);
                    progress.check();
                    progress.stage("Starting Java…");
                    game = JavaGameActivity.request(this, session, home, files, fabric, x86);
                }
                runOnUiThread(() -> {
                    if (!endPreparation(progress) || MinecraftSession.forPlay() != session) {
                        if (horizon) new java.io.File(getFilesDir(), HorizonLaunch.REQUEST).delete();
                        if (MinecraftSession.forPlay() != session) sendError("Account changed. Open the instance again.");
                        return;
                    }
                    horizonRunning = horizon;
                    openedAt = android.os.SystemClock.elapsedRealtime();
                    long launchTime=System.currentTimeMillis();
                    checkpoint = (seconds, status) -> {
                        int reason=status==Integer.MIN_VALUE ? SessionHistory.systemReason(this,horizon,launchTime) : 0;
                        SessionHistory.record(home, seconds, status, horizon, reason);
                        if (status == 0 && tree.equals(currentLibraryTree()))
                            sendLibraryResult(SafInstanceLibrary.list(this, tree, id));
                        if (!new java.io.File(home, "saves").isDirectory()) return;
                        try { GameHome.archive(this, tree, id, home); }
                        catch (Exception error) { sendError("Could not export saves. Your local copy is safe."); }
                    };
                    try { startActivityForResult(game, REQUEST_GAME); }
                    catch (RuntimeException error) {
                        if (horizon) new java.io.File(getFilesDir(), HorizonLaunch.REQUEST).delete();
                        horizonRunning = false;
                        checkpoint = null; sendError("Unable to open the game window."); }
                });
            } catch (Exception e) {
                runOnUiThread(() -> {
                    if (!endPreparation(progress)) return;
                    String reason = safeMessage(e);
                    new android.app.AlertDialog.Builder(this).setTitle("Could not prepare the game")
                            .setMessage(reason + "\nVerified files will be reused on retry.")
                            .setCancelable(false)
                            .setPositiveButton("Retry", (d, button) -> prepareGame(command))
                            .setNegativeButton("Close", (d, button) -> sendError(reason)).show();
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
                } catch (Exception e) { list.put("skin_error", "Import the PNG again to restore your preview."); }
                sendLibraryResult(list);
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
            } else {
                sendError("Unknown library operation");
            }
        } catch (Exception e) {
            sendError(safeMessage(e));
        }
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
                try {
                    result.put("profile_name", session == null ? "" : session.name);
                    result.put("profile_status", session == null
                            ? (MicrosoftSignIn.enabled() ? "Sign in from the launch screen to verify your account." : "Microsoft sign-in is disabled for this build.")
                            : (session.offlineOnly() ? "Offline profile saved on this device." : "Minecraft Java ownership verified."));
                } catch (JSONException ignored) { }
            }
            libraryResult(result.toString());
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "Rust libraryResult callback is not linked", e);
        }
    }

    private static native void libraryResult(String json);
}
