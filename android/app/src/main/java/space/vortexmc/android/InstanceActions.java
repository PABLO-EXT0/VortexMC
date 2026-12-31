package space.vortexmc.android;

import android.app.AlertDialog;
import android.net.Uri;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Executor;
import java.util.function.Consumer;
import java.util.function.IntConsumer;

final class InstanceActions {
    private InstancePacks.Kind requestedPack;
    private final VortexActivity activity;
    private final Uri tree;
    private final String id;
    private final JSONObject source;
    private final List<JSONObject> others = new ArrayList<>();
    private final Executor io;
    private final Consumer<JSONObject> done;
    private final Consumer<String> error;

    InstanceActions(VortexActivity activity, Uri tree, String id, JSONArray items, Executor io,
                    Consumer<JSONObject> done, Consumer<String> error) throws Exception {
        this.activity = activity;
        this.tree = tree;
        this.id = id;
        this.io = io;
        this.done = done;
        this.error = error;
        JSONObject current = null;
        for (int i = 0; i < items.length(); i++) {
            JSONObject row = items.getJSONObject(i);
            if (row.getString("id").equals(id)) current = row;
            else others.add(row);
        }
        if (current == null) throw new IOException("Instance no longer available.");
        source = current;
    }

    private interface Work { void run() throws Exception; }
    private void background(Work work) {
        io.execute(() -> {
            try { work.run(); }
            catch (Exception e) { error.accept(e.getMessage() == null ? "Instance operation failed." : e.getMessage()); }
        });
    }

    private void close() { done.accept(new JSONObject()); }
    private void choose(String title, String[] rows, IntConsumer pick) {
        activity.runOnUiThread(() -> {
            if (activity.isFinishing() || activity.isDestroyed()) { close(); return; }
            new AlertDialog.Builder(activity).setTitle(title)
                    .setItems(rows, (d, i) -> pick.accept(i))
                    .setNegativeButton("Cancel", (d, i) -> close())
                    .setOnCancelListener(d -> close()).show();
        });
    }

    private boolean importingWorld;

    void show() {
        String loader = source.optString("loader");
        boolean fabric = "fabric".equals(loader);
        boolean quilt = "quilt".equals(loader);
        boolean modded = fabric || quilt;
        boolean horizon = "horizon".equals(loader);
        String[] actions = horizon ? new String[]{"Duplicate", "Copy world", "Sessions and crash log", "Horizon mods", "Import Horizon resources…"}
                : modded ? new String[]{"Duplicate", "Copy world", "Sessions and crash log", quilt ? "Quilt mods" : "Fabric mods", "Resource packs", "Shader packs", "Import Modrinth pack…"}
                : new String[]{"Duplicate", "Copy world", "Sessions and crash log", "Resource packs"};
        String[] rows = java.util.Arrays.copyOf(actions, actions.length + 2);
        rows[actions.length+1] = "Delete instance…";
        rows[actions.length] = "Import saved world…";
        choose(source.optString("name"), rows, action -> {
            if (action == actions.length+1) {
                String name=source.optString("name");
                android.widget.EditText confirm=new android.widget.EditText(activity);
                confirm.setSingleLine(true);
                confirm.setHint("Instance name");
                new AlertDialog.Builder(activity).setTitle("Delete "+name+"?")
                    .setMessage("This permanently removes this instance, including its worlds, mods and checkpoints. Type the instance name to confirm.")
                    .setView(confirm).setNegativeButton("Cancel",(d,i)->close()).setOnCancelListener(d->close())
                    .setPositiveButton("Delete",(d,i)->{
                        if (!name.equals(confirm.getText().toString())) { error.accept("Name did not match. Nothing deleted."); return; }
                        background(()->{
                            if (!tree.equals(activity.currentLibraryTree())) throw new IOException("Library changed. Select the instance again.");
                            done.accept(SafInstanceLibrary.deleteInstance(activity,tree,id,name));
                        });
                    }).show();
                return;
            }
            if (action == actions.length) {
                new AlertDialog.Builder(activity).setTitle("Import saved world")
                    .setMessage("Close the game first. Select a world folder containing level.dat from a save or checkpoint. Existing worlds are never replaced. Use a new instance to restore a world with the same name.")
                    .setNegativeButton("Cancel", (d,i)->close()).setOnCancelListener(d->close())
                    .setPositiveButton("Choose folder", (d,i)->{
                        importingWorld = true;
                        activity.pickResources(this);
                    }).show();
                return;
            }
            if (action == 0) background(() -> done.accept(SafInstanceLibrary.duplicate(activity, tree, new JSONObject().put("id", id))));
            else if (action == 1) background(this::worlds);
            else if (action == 2) background(this::history);
            else if (action==4 && horizon) pickResources();
            else if (action==6) {
                if (!fabric && !"quilt".equals(loader)) { error.accept("Select a Fabric or Quilt instance."); return; }
                new AlertDialog.Builder(activity).setTitle("Import a trusted Modrinth pack?")
                    .setMessage("The launcher will download required mods from Modrinth. Mods can run code with launcher permissions. Consider duplicating the instance first.")
                    .setNegativeButton("Cancel",(d,i)->close()).setOnCancelListener(d->close())
                    .setPositiveButton("Select .mrpack",(d,i)->pickPack(InstancePacks.Kind.MODPACK)).show();
            }
            else if (!horizon && (!modded || action>=4)) background(()->packs(action==5 ? InstancePacks.Kind.SHADER : InstancePacks.Kind.RESOURCE));
            else background(this::mods);
        });
    }

    void pickResources() {
        if (!"horizon".equals(source.optString("loader")) || !"26.3".equals(source.optString("version"))) {
            error.accept("Choose a Horizon 26.3 instance.");
            return;
        }
        new AlertDialog.Builder(activity).setTitle("Import prepared Horizon resources")
                .setMessage("Select the 26.3 folder from your trusted Android installation under .local/horizon-client. Vortex copies its contents into this instance. Existing data is never replaced.")
                .setPositiveButton("Choose folder", (d, i) -> activity.pickResources(this))
                .setNegativeButton("Cancel", (d, i) -> close()).setOnCancelListener(d -> close()).show();
    }

    void resourcesPicked(Uri uri) {
        if (uri == null) { close(); return; }
        background(() -> {
            if (!tree.equals(activity.currentLibraryTree())) throw new IOException("Library changed. Choose the instance again.");
            File home = GameHome.stage(activity, tree, id);
            if (importingWorld) {
                File world = GameHome.importWorld(activity, uri, home);
                done.accept(SafInstanceLibrary.list(activity, tree, id).put("message", "Imported " + world.getName()));
                return;
            }
            GameHome.importResources(activity, uri, home);
            done.accept(SafInstanceLibrary.list(activity, tree, id).put("message", "Horizon resources imported."));
        });
    }

    private void history() throws Exception {
        JSONObject stats = SessionHistory.read(GameHome.existing(activity, tree, id));
        StringBuilder text = new StringBuilder();
        text.append(stats.optLong("sessions")).append(" sessions · ").append(stats.optLong("playtime_s")/60)
                .append(" minutes total\nLongest session · ").append(stats.optLong("longest_session_s")/60).append(" minutes");
        JSONArray recent = stats.optJSONArray("recent");
        if (recent != null) for (int i=0; i<recent.length(); i++) text.append("\n").append(recent.optString(i));
        JSONArray failures=stats.optJSONArray("failures");
        if(failures!=null && failures.length()>0) {
            text.append("\n\nUnexpected exits");
            for(int i=0;i<failures.length();i++) {
                JSONObject f=failures.getJSONObject(i);
                text.append("\n").append(android.text.format.DateFormat.format("MMM d, HH:mm",f.getLong("timestamp")*1000L))
                    .append(f.getBoolean("horizon") ? " · Horizon · " : " · Java · ")
                    .append(SessionHistory.describe(f.getInt("code"),f.getInt("reason")));
            }
        }
        activity.runOnUiThread(() -> new AlertDialog.Builder(activity).setTitle("Sessions and crash log")
                .setMessage(text.toString()).setPositiveButton("Done", (d, i) -> close())
                .setOnCancelListener(d -> close()).show());
    }

    private void worlds() throws Exception {
        if (others.isEmpty()) throw new IOException("Create a second instance to copy a world.");
        File home = GameHome.stage(activity, tree, id);
        if (!new File(home, "saves").isDirectory()) throw new IOException("No worlds saved yet.");
        List<String> names = WorldTransfer.list(home);
        if (names.isEmpty()) throw new IOException("No complete, unlocked worlds found.");
        String[] labels = new String[others.size()];
        for (int i = 0; i < labels.length; i++) {
            JSONObject row = others.get(i);
            labels[i] = row.getString("name") + " · " + row.getString("loader") + " " + row.getString("version");
        }
        choose("Copy world", names.toArray(new String[0]), i ->
            choose("Copy to", labels, j -> new AlertDialog.Builder(activity)
                .setTitle("Copy " + names.get(i) + "?")
                .setMessage("The original stays intact. This copies the world without converting it. Different versions, engines or mods may be incompatible. Avoid opening a world in an older version.")
                .setNegativeButton("Cancel", (d, which) -> close())
                .setOnCancelListener(d -> close())
                .setPositiveButton("Copy", (d, which) -> background(() -> {
                    String targetId = others.get(j).getString("id");
                    File target = GameHome.stage(activity, tree, targetId);
                    WorldTransfer.copy(home, names.get(i), target);
                    try { GameHome.archive(activity, tree, targetId, target); }
                    catch (Exception e) { throw new IOException("Copied locally. Could not save the folder checkpoint."); }
                    done.accept(new JSONObject().put("message", "World copied to " + labels[j]));
                })).show()));
    }

    private void mods() throws Exception {
        File home = GameHome.stage(activity, tree, id);
        if ("horizon".equals(source.optString("loader"))) {
            List<HorizonMods.Mod> packages = HorizonMods.list(home);
            String[] choices = new String[packages.size() + 1];
            choices[0] = "Import a Horizon .hmod…";
            for (int i = 0; i < packages.size(); i++) {
                HorizonMods.Mod mod = packages.get(i);
                choices[i+1] = (mod.enabled ? "Disable " : "Enable ") + mod.name + " " + mod.version;
            }
            choose("Horizon mods", choices, i -> {
                if (i == 0) activity.pickMod(this);
                else background(() -> {
                    HorizonMods.Mod mod = packages.get(i-1);
                    HorizonMods.setEnabled(home, mod.id, !mod.enabled);
                    mods();
                });
            });
            return;
        }
        boolean quilt = "quilt".equals(source.optString("loader"));
        String loaderName = quilt ? "Quilt" : "Fabric";
        List<FabricMods.Mod> mods = FabricMods.list(home);
        String[] labels = new String[mods.size() + 1];
        labels[0] = "Import a " + loaderName + " JAR…";
        for (int i = 0; i < mods.size(); i++) {
            FabricMods.Mod mod = mods.get(i);
            labels[i+1] = (mod.enabled ? "Disable " : "Enable ") + mod.name + " " + mod.version;
        }
        choose(loaderName + " mods", labels, i -> {
            if (i == 0) new AlertDialog.Builder(activity).setTitle("Import a trusted mod")
                    .setMessage("Mods run code with the launcher's permissions. Use only trusted " + loaderName + " mods for this game version.")
                    .setNegativeButton("Cancel", (d, which) -> close())
                    .setOnCancelListener(d -> close())
                    .setPositiveButton("Choose file", (d, which) -> activity.pickMod(this)).show();
            else background(() -> {
                FabricMods.Mod mod = mods.get(i-1);
                FabricMods.setEnabled(home, mod.id, !mod.enabled);
                mods();
            });
        });
    }

    private void pickPack(InstancePacks.Kind kind) {
        requestedPack=kind;
        activity.pickMod(this);
    }

    private void packs(InstancePacks.Kind kind) throws Exception {
        File home=GameHome.stage(activity,tree,id);
        List<String> files=InstancePacks.list(home,kind);
        String[] labels=new String[files.size()+1];
        labels[0]="Import local ZIP…";
        for(int i=0;i<files.size();i++) {
            String name=files.get(i);
            labels[i+1]=name.endsWith(".disabled") ? "Restore "+name.substring(0,name.length()-9) : "Disable "+name;
        }
        choose(kind==InstancePacks.Kind.RESOURCE ? "Resource packs · select in game" : "Shader packs · requires a compatible mod",labels,i->{
            if(i==0) pickPack(kind);
            else background(()->{ InstancePacks.toggle(home,kind,files.get(i-1)); packs(kind); });
        });
    }

    void picked(Uri uri) {
        if (uri == null) { close(); return; }
        if (requestedPack!=null) {
            InstancePacks.Kind kind=requestedPack;
            requestedPack=null;
            Preparation progress=new Preparation(activity);
            progress.stage("Checking selected archive…");
            background(()->{
                try {
                    if (!tree.equals(activity.currentLibraryTree())) throw new IOException("Library changed. Select the instance again.");
                    InstancePacks.importFile(activity,GameHome.stage(activity,tree,id),uri,kind,progress);
                    done.accept(new JSONObject().put("message","Pack installed in "+source.optString("name")));
                } catch (java.util.concurrent.CancellationException cancelled) { close(); }
                finally { activity.runOnUiThread(progress::close); }
            });
            return;
        }
        background(() -> {
            File home = GameHome.stage(activity, tree, id);
            if ("horizon".equals(source.optString("loader"))) HorizonMods.importMod(activity, uri, home);
            else FabricMods.importJar(activity, uri, home);
            mods();
        });
    }
}
