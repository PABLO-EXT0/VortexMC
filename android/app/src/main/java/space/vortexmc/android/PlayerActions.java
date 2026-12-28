package space.vortexmc.android;

import android.app.AlertDialog;
import android.widget.Toast;
import java.util.List;
import java.util.concurrent.Executor;
import java.util.function.Consumer;
import org.json.JSONObject;

final class PlayerActions {
    private final VortexActivity activity;
    private final Executor io;
    private final Consumer<JSONObject> done;
    private final Consumer<String> error;
    private final MinecraftSession owner = MinecraftSession.current();

    PlayerActions(VortexActivity activity, Executor io, Consumer<JSONObject> done, Consumer<String> error) {
        this.activity=activity;
        this.io=io;
        this.done=done;
        this.error=error;
    }

    static boolean handles(String action) {
        return "Catalog".equals(action) || "capes".equals(action) || "apply".equals(action);
    }

    private interface Work { void run() throws Exception; }
    private void background(String message, Work task) {
        io.execute(()->{
            try { task.run(); }
            catch (Exception e) { error.accept(message); }
        });
    }
    private void ui(Runnable r) {
        activity.runOnUiThread(()->{
            if (activity.isDestroyed() || activity.isFinishing()) return;
            r.run();
        });
    }
    private void finish() { done.accept(new JSONObject()); }
    private AlertDialog.Builder dialog(String title) {
        return new AlertDialog.Builder(activity).setTitle(title)
            .setNegativeButton("Cancel",(d,i)->finish()).setOnCancelListener(d->finish());
    }
    private String[] labels(List<PlayerContent.Entry> rows) {
        String[] labels=new String[rows.size()];
        for(int i=0;i<labels.length;i++) labels[i]=rows.get(i).label;
        return labels;
    }

    void start(String action) {
        if ("Catalog".equals(action)) { catalog(0); return; }
        if ("capes".equals(action)) {
            ui(()->dialog("Local capes · All instances").setItems(LocalSkin.CAPE_NAMES,(d,i)->{
                String capeId = LocalSkin.CAPE_IDS[i];
                background("Could not update local cape.", () -> {
                    boolean equipped = LocalSkin.equipLocalCape(activity, capeId);
                    ui(() -> Toast.makeText(activity,
                            equipped ? "Local cape applied to all instances" : "Cape removed",
                            Toast.LENGTH_SHORT).show());
                    done.accept(LocalSkin.load(activity));
                });
            }).show());
            return;
        }
        background("Select a skin first.",()->{
            String id=LocalSkin.remember(activity);
            LocalSkin.syncAllStagedHomes(activity);
            if (owner==null || owner.offlineOnly()) {
                ui(()->Toast.makeText(activity,"Global skin applied to all instances",Toast.LENGTH_SHORT).show());
                finish();
                return;
            }
            String[] choices = {"Apply locally (all instances)", "Upload to Minecraft profile · Classic", "Upload to Minecraft profile · Slim"};
            ui(()->dialog("Apply skin").setItems(choices,(d,i)->{
                if (i==0) {
                    Toast.makeText(activity,"Global skin applied to all instances",Toast.LENGTH_SHORT).show();
                    finish();
                } else {
                    String variant = i==1 ? "classic" : "slim";
                    confirm("Upload the selected PNG to Minecraft as your "+variant+" skin?",
                            ()->PlayerContent.upload(activity,owner,variant,id));
                }
            }).show());
        });
    }

    private void confirm(String message, Work update) {
        dialog("Change "+owner.name+"’s profile?").setMessage(message)
            .setPositiveButton("Apply",(d,i)->background("Could not confirm the change. Check your Minecraft profile.",()->{
                update.run();
                ui(()->Toast.makeText(activity,"Minecraft profile updated",Toast.LENGTH_SHORT).show());
                finish();
            })).show();
    }

    private void catalog(int offset) {
        background("Laby.net is unavailable. Local skins are still available.",()->{
            JSONObject response=PlayerContent.page(offset);
            List<PlayerContent.Entry> rows=PlayerContent.catalog(response);
            if (rows.isEmpty()) { error.accept("No more compatible skins found."); return; }
            ui(()->{
                AlertDialog.Builder page=dialog("Laby.net · Select a skin to save locally")
                    .setItems(labels(rows),(d,i)->background("Cannot preview this skin. Choose a 64 × 64 PNG.",
                            ()->done.accept(PlayerContent.preview(activity,rows.get(i).id))));
                if (offset>0) page.setNeutralButton("Previous",(d,i)->catalog(offset-PlayerContent.PAGE));
                if (response.optJSONArray("results").length()>=PlayerContent.PAGE)
                    page.setPositiveButton("Next",(d,i)->catalog(offset+PlayerContent.PAGE));
                page.show();
            });
        });
    }
}
