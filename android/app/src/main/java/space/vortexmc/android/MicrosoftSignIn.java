package space.vortexmc.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.widget.TextView;
import org.json.JSONObject;
import java.io.*;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.atomic.AtomicBoolean;

/** Developer-only, user-initiated Microsoft device authorization; never persists access tokens. */
final class MicrosoftSignIn {
    // Same public client configuration currently shipped by the VortexMC desktop launcher.
    private static final String CLIENT_ID = "00000000402b5328";
    private static final String SCOPE = "service::user.auth.xboxlive.com::MBI_SSL offline_access";
    private static final String MS_CODE = "https://login.live.com/oauth20_connect.srf";
    private static final String MS_TOKEN = "https://login.live.com/oauth20_token.srf";
    private static final String SITE = "https://www.microsoft.com/link";
    private static final String XBL = "https://user.auth.xboxlive.com/user/authenticate";
    private static final String XSTS = "https://xsts.auth.xboxlive.com/xsts/authorize";
    private static final String MINECRAFT = "https://api.minecraftservices.com/authentication/login_with_xbox";
    private static final int LIMIT = 1024 * 1024;
    private final Activity activity;
    private final Runnable success, onExit;
    private final AtomicBoolean cancelled = new AtomicBoolean(false);
    private AlertDialog dialog;
    private Thread worker;

    MicrosoftSignIn(Activity activity, Runnable success, Runnable onExit) { this.activity = activity; this.success = success; this.onExit = onExit; }
    static boolean enabled(boolean debug, boolean optIn) { return debug && optIn; }
    static boolean enabled() { return enabled(BuildConfig.DEBUG, BuildConfig.MINECRAFT_SIGN_IN); }

    void start() {
        if (!enabled()) return;
        dialog = new AlertDialog.Builder(activity).setTitle("Microsoft sign-in")
            .setMessage("Requesting a device code from Microsoft…")
            .setNegativeButton("Cancel", (d, w) -> abort()).setOnCancelListener(d -> abort()).create();
        dialog.show();
        worker = new Thread(this::run, "vortex-microsoft-auth");
        worker.start();
    }
    void cancel() {
        if (!cancelled.compareAndSet(false, true)) return;
        if (worker != null) worker.interrupt();
    }
    private void abort() {
        cancel();
        if (!activity.isFinishing() && !activity.isDestroyed()) onExit.run();
    }
    private void check() throws InterruptedException {
        if (cancelled.get() || Thread.currentThread().isInterrupted()) throw new InterruptedException();
    }
    private void post(Runnable action) { activity.runOnUiThread(() -> { if (!activity.isFinishing() && !activity.isDestroyed() && !cancelled.get()) action.run(); }); }
    private void code(String code) {
        post(() -> {
            if (dialog != null) dialog.dismiss();
            TextView text = new TextView(activity);
            text.setPadding(32, 24, 32, 24); text.setTextSize(18); text.setTextIsSelectable(true);
            text.setText("Open the official Microsoft page and enter this code:\n\n" + code + "\n\nWaiting for sign-in…");
            dialog = new AlertDialog.Builder(activity).setTitle("Sign in with Microsoft").setView(text)
                .setPositiveButton("Open Microsoft", null).setNegativeButton("Cancel", (d,w) -> abort())
                .setOnCancelListener(d -> abort()).create();
            dialog.show();
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
                try { activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(SITE))); }
                catch (RuntimeException e) { text.setText("Open " + SITE + " in a browser and enter:\n\n" + code); }
            });
        });
    }
    private void fail(String message) {
        post(() -> {
            if (dialog != null) dialog.dismiss();
            new AlertDialog.Builder(activity).setTitle("Microsoft sign-in failed").setMessage(message)
                .setPositiveButton("OK", (d,w) -> onExit.run()).setOnCancelListener(d -> onExit.run()).show();
        });
    }
    private void run() {
        try {
            Reply d = form(MS_CODE, "client_id", CLIENT_ID, "scope", SCOPE, "response_type", "device_code");
            String userCode = d.body.optString("user_code"), deviceCode = d.body.optString("device_code");
            if (d.status != 200 || !userCode.matches("[A-Za-z0-9-]{4,24}") || deviceCode.isEmpty()) throw new IOException("Microsoft did not issue a sign-in code.");
            int interval = Math.max(5, Math.min(60, d.body.optInt("interval", 5)));
            long deadline = android.os.SystemClock.elapsedRealtime() + 1000L * Math.max(60, Math.min(1800, d.body.optInt("expires_in", 900)));
            code(userCode);
            String msa = null;
            while (android.os.SystemClock.elapsedRealtime() < deadline) {
                check(); Thread.sleep(interval * 1000L); check();
                if (android.os.SystemClock.elapsedRealtime() >= deadline) break;
                Reply poll = form(MS_TOKEN, "grant_type", "urn:ietf:params:oauth:grant-type:device_code", "client_id", CLIENT_ID, "device_code", deviceCode);
                if (poll.status == 200) { msa = required(poll.body, "access_token"); break; }
                String e = poll.body.optString("error");
                if ("slow_down".equals(e) || poll.status == 429) { interval = Math.min(60, interval + 5); continue; }
                if (!"authorization_pending".equals(e)) throw new IOException("Microsoft rejected or cancelled the sign-in. Please try again.");
            }
            if (msa == null) throw new IOException("The Microsoft sign-in code expired.");
            check();
            Reply xbox = json(XBL, new JSONObject().put("Properties", new JSONObject().put("AuthMethod", "RPS")
                    .put("SiteName", "user.auth.xboxlive.com").put("RpsTicket", "t=" + msa))
                .put("RelyingParty", "http://auth.xboxlive.com").put("TokenType", "JWT"));
            if (xbox.status != 200) throw new IOException("Xbox Live refused the sign-in.");
            check();
            Reply xsts = json(XSTS, new JSONObject().put("Properties",new JSONObject().put("SandboxId","RETAIL")
                    .put("UserTokens",new org.json.JSONArray().put(required(xbox.body,"Token"))))
                .put("RelyingParty","rp://api.minecraftservices.com/").put("TokenType","JWT"));
            if (xsts.status != 200) throw new IOException("Xbox Live authorization was refused. Check your Xbox profile and family settings.");
            JSONObject claims = xsts.body.getJSONObject("DisplayClaims").getJSONArray("xui").getJSONObject(0);
            String identity = "XBL3.0 x=" + required(claims,"uhs") + ";" + required(xsts.body,"Token");
            check();
            Reply mc = json(MINECRAFT,new JSONObject().put("identityToken",identity));
            if (mc.status == 403) throw new IOException("Minecraft Services refused this application registration. It may require Mojang approval.");
            if (mc.status != 200) throw new IOException("Minecraft Services rejected the sign-in.");
            String token=required(mc.body,"access_token");
            String xuid=claims.optString("xid","");
            if (!xuid.matches("[0-9]{1,20}")) xuid=playerXuid(token);
            check(); MinecraftSession verified = MinecraftSession.verify(token,xuid,CLIENT_ID, () -> !cancelled.get());
            if (cancelled.get() && MinecraftSession.current() == verified) MinecraftSession.signOut();
            check();
            post(() -> { if (dialog != null) dialog.dismiss(); success.run(); });
        } catch (InterruptedException ignored) {
            Thread.currentThread().interrupt();
        } catch (IOException e) {
            // HTTP and JSON bodies can include tokens; only protocol-generated messages may be shown.
            String message=e.getMessage();
            if (message==null || !(message.startsWith("Microsoft ") || message.startsWith("The Microsoft ") || message.startsWith("Xbox Live ") || message.startsWith("Minecraft Services ") || message.startsWith("This Microsoft account") || message.startsWith("Could not save offline profile"))) message="Unable to complete sign-in. Check your connection and try again.";
            fail(message);
        } catch (Exception e) { fail("Unable to complete sign-in. Please try again."); }
    }
    private static String playerXuid(String token) throws Exception {
        // Metadata for launch arguments only; MinecraftSession verifies the bearer with the server.
        String[] parts=token.split("\\."); if(parts.length<2)throw new IOException("Minecraft Services did not provide an Xbox user ID.");
        String xuid=new JSONObject(new String(android.util.Base64.decode(parts[1], android.util.Base64.URL_SAFE | android.util.Base64.NO_WRAP | android.util.Base64.NO_PADDING), StandardCharsets.UTF_8)).optString("xuid","");
        if(!xuid.matches("[0-9]{1,20}")) throw new IOException("Minecraft Services did not provide an Xbox user ID.");
        return xuid;
    }
    private static String required(JSONObject o,String k) throws IOException { String v=o.optString(k,""); if(v.isEmpty() || v.length()>16384) throw new IOException("Missing required authorization data."); return v; }
    private static Reply form(String endpoint,String... pairs) throws Exception {
        StringBuilder b=new StringBuilder();
        for(int i=0;i<pairs.length;i+=2){if(i>0)b.append('&'); b.append(URLEncoder.encode(pairs[i],"UTF-8")).append('=').append(URLEncoder.encode(pairs[i+1],"UTF-8"));}
        return request(endpoint,"application/x-www-form-urlencoded",b.toString());
    }
    private static Reply json(String endpoint,JSONObject body) throws Exception { return request(endpoint,"application/json",body.toString()); }
    private static Reply request(String endpoint,String type,String body) throws Exception {
        if (!(endpoint.equals(MS_CODE)||endpoint.equals(MS_TOKEN)||endpoint.equals(XBL)||endpoint.equals(XSTS)||endpoint.equals(MINECRAFT))) throw new IOException("Unexpected authorization endpoint.");
        HttpURLConnection c=(HttpURLConnection)new URL(endpoint).openConnection();
        c.setRequestMethod("POST"); c.setConnectTimeout(15000); c.setReadTimeout(20000); c.setInstanceFollowRedirects(false); c.setDoOutput(true); c.setRequestProperty("Content-Type",type); c.setRequestProperty("Accept","application/json");
        try {
            try(OutputStream out=c.getOutputStream()){out.write(body.getBytes(StandardCharsets.UTF_8));}
            int status=c.getResponseCode(); if(status>=300&&status<400)throw new IOException("Authorization redirect refused.");
            InputStream in=status>=400?c.getErrorStream():c.getInputStream();
            if(in==null)return new Reply(status,new JSONObject());
            try(InputStream stream=in; ByteArrayOutputStream out=new ByteArrayOutputStream()){
                byte[] buf=new byte[8192]; int n,total=0; while((n=stream.read(buf))!=-1){total+=n;if(total>LIMIT)throw new IOException("Authorization response too large.");out.write(buf,0,n);}
                try{return new Reply(status,new JSONObject(out.toString("UTF-8")));}catch(org.json.JSONException e){return new Reply(status,new JSONObject());}
            }
        } finally {c.disconnect();}
    }
    private static final class Reply { final int status; final JSONObject body; Reply(int status,JSONObject body){this.status=status;this.body=body;} }
}
