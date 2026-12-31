package space.vortexmc.android;

import android.app.Activity;
import android.app.Dialog;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ClipDrawable;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.widget.Toast;

import androidx.core.content.FileProvider;

import org.bouncycastle.crypto.params.Ed25519PublicKeyParameters;
import org.bouncycastle.crypto.signers.Ed25519Signer;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.lang.ref.WeakReference;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Base64;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;
import java.util.zip.ZipFile;

/** Signed, stable-channel Android update feed with explicit Skylands modal UX and live progress. */
public final class AndroidUpdates {
    public interface Listener {
        void onStatus(String status);
        void onDownloadProgress(String id, String title, String stage, String detail, float fraction, boolean openPanel, boolean done);
        void onNotification(String id, String title, String body, String level, String actionLabel, String actionOp);
    }

    static final String FEED = "https://github.com/PABLO-EXT0/VortexMC-releases/releases/download/android-stable/update-android.json";
    static final String PUBLIC_KEY = "iTd8FgCbEXimze0Az/HGM6ZB/H3vlogAz6/GUTAfuvo=";
    private static final String PACKAGE = "space.vortexmc.android";
    private static final String REPO = "PABLO-EXT0/VortexMC-releases";
    private static final String DOWNLOAD_ID = "app-update";

    private static final int COLOR_CARD_BG = Color.parseColor("#1b1826");
    private static final int COLOR_CARD_BORDER = Color.parseColor("#35304a");
    private static final int COLOR_AMBER = Color.parseColor("#f5a623");
    private static final int COLOR_AMBER_TINT = Color.parseColor("#2bf5a623");
    private static final int COLOR_AMBER_TEXT_ON_SOLID = Color.parseColor("#18130a");
    private static final int COLOR_GREEN = Color.parseColor("#34d399");
    private static final int COLOR_GREEN_TINT = Color.parseColor("#2834d399");
    private static final int COLOR_RED = Color.parseColor("#f87171");
    private static final int COLOR_RED_TINT = Color.parseColor("#2bef4444");
    private static final int COLOR_HEADLINE = Color.parseColor("#f5efe6");
    private static final int COLOR_SUBTITLE = Color.parseColor("#b8b1c8");
    private static final int COLOR_BODY = Color.parseColor("#d6d0e3");
    private static final int COLOR_TRACK = Color.parseColor("#2a2538");
    private static final int COLOR_SECONDARY_BG = Color.parseColor("#282336");
    private static final int COLOR_SECONDARY_BORDER = Color.parseColor("#3c3652");
    private static final int COLOR_SECONDARY_TEXT = Color.parseColor("#e6e0f0");

    private static final ExecutorService CHECK_WORKER = Executors.newSingleThreadExecutor();
    private static final ExecutorService DOWNLOAD_WORKER = Executors.newSingleThreadExecutor();
    private static final AtomicBoolean downloading = new AtomicBoolean(false);

    private static volatile Listener listener;
    private static volatile Release pendingRelease;
    private static volatile AtomicBoolean activeCancel;

    // UI-thread only dialog state.
    private static Dialog activeDialog;
    private static WeakReference<Activity> activeDialogActivity = new WeakReference<>(null);
    private static DialogViews activeViews;

    private AndroidUpdates() {}

    public static void setListener(Listener l) {
        listener = l;
    }

    /** Checks the stable feed on startup and surfaces an update card without auto-downloading. */
    public static void check(Activity activity) {
        checkInternal(activity, null, false);
    }

    /** Reports human-readable update status for the Updates tray and opens the Skylands card if newer. */
    public static void checkStatus(Activity activity, Consumer<String> onStatus) {
        checkInternal(activity, onStatus, true);
    }

    private static void checkInternal(Activity activity, Consumer<String> onStatus, boolean userInitiated) {
        if (activity == null) return;
        if (BuildConfig.DEBUG || !BuildConfig.APPLICATION_ID.equals(PACKAGE)) {
            if (userInitiated) {
                reportStatus(onStatus, "Debug build (" + BuildConfig.VERSION_NAME + ") — manual APK install");
            }
            return;
        }
        if (userInitiated) {
            reportStatus(onStatus, "Checking stable channel…");
        }
        CHECK_WORKER.execute(() -> {
            try {
                Release release = fetchAndVerifyRelease(activity);
                pendingRelease = release;
                if (release.versionCode <= appVersion(activity)) {
                    if (userInitiated) {
                        reportStatus(onStatus, "Up to date · v" + BuildConfig.VERSION_NAME);
                    }
                    return;
                }
                boolean cached = isCachedVerified(activity, release);
                String statusText = cached
                        ? "Ready to install · v" + release.versionName
                        : "Update available · v" + release.versionName + " (" + formatSize(release.size) + ")";
                reportStatus(onStatus, statusText);
                emitNotification(
                        DOWNLOAD_ID,
                        "VortexMC v" + release.versionName + " available",
                        cached
                                ? "Downloaded and verified. Tap to install."
                                : "Current v" + BuildConfig.VERSION_NAME + " → v" + release.versionName
                                        + " (" + formatSize(release.size) + "). Tap to download.",
                        "info",
                        cached ? "Install" : "Download",
                        cached ? "install_update" : "download_update"
                );
                if (!downloading.get()) {
                    if (cached) {
                        showReadyCard(activity, release);
                    } else {
                        showAvailableCard(activity, release);
                    }
                } else if (userInitiated) {
                    showDownloadingCard(activity, release, -1f, "Downloading update…");
                }
            } catch (Exception e) {
                android.util.Log.w("AndroidUpdates", "Stable update check failed: " + e.getClass().getSimpleName());
                if (userInitiated) {
                    String msg = e.getMessage();
                    String detail = (msg != null && !msg.trim().isEmpty()) ? msg : e.getClass().getSimpleName();
                    reportStatus(onStatus, "Update check failed (" + detail + ")");
                }
            }
        });
    }

    /** Downloads and verifies the pending release with live Skylands modal + Downloads tray progress. */
    public static void startDownload(Activity activity) {
        if (activity == null || BuildConfig.DEBUG || !BuildConfig.APPLICATION_ID.equals(PACKAGE)) return;
        if (!downloading.compareAndSet(false, true)) {
            Release current = pendingRelease;
            if (current != null) {
                showDownloadingCard(activity, current, -1f, "Downloading update…");
            }
            return;
        }
        final AtomicBoolean cancel = new AtomicBoolean(false);
        activeCancel = cancel;
        DOWNLOAD_WORKER.execute(() -> {
            Release release = pendingRelease;
            try {
                if (release == null) {
                    emitStatus("Checking stable channel…");
                    release = fetchAndVerifyRelease(activity);
                    pendingRelease = release;
                    if (release.versionCode <= appVersion(activity)) {
                        emitStatus("Up to date · v" + BuildConfig.VERSION_NAME);
                        return;
                    }
                }
                final Release target = release;
                final File apk = apkFile(activity, target);
                final long startMs = System.currentTimeMillis();
                final boolean[] firstTick = { true };

                showDownloadingCard(activity, target, 0f, "0 B / " + formatSize(target.size));
                emitStatus("Downloading v" + target.versionName + " · 0%");

                VerifiedDownload.fetch(
                        new URL(target.url),
                        apk,
                        target.size,
                        target.sha256,
                        (downloaded, total) -> {
                            float fraction = total > 0 ? Math.min(1f, Math.max(0f, (float) downloaded / (float) total)) : 0f;
                            int pct = Math.round(fraction * 100f);
                            double elapsedSec = Math.max(0.25, (System.currentTimeMillis() - startMs) / 1000.0);
                            long bytesPerSec = (long) (downloaded / elapsedSec);
                            String detail = formatSize(downloaded) + " / " + formatSize(total)
                                    + (bytesPerSec > 0 ? " · " + formatSize(bytesPerSec) + "/s" : "");
                            boolean openPanel = firstTick[0];
                            firstTick[0] = false;
                            emitProgress(DOWNLOAD_ID, "VortexMC v" + target.versionName,
                                    "Downloading update…", detail, fraction, openPanel, false);
                            emitStatus("Downloading v" + target.versionName + " · " + pct + "%");
                            updateDownloadingCard(activity, fraction, pct + "%", detail);
                        },
                        cancel
                );

                if (cancel.get()) {
                    throw new IOException("Download cancelled");
                }

                emitProgress(DOWNLOAD_ID, "VortexMC v" + target.versionName,
                        "Verifying…", "Verifying SHA-256 & APK signature…", 0.98f, false, false);
                emitStatus("Verifying v" + target.versionName + "…");
                updateVerifyingCard(activity, target);

                verifyInstalledCertificate(activity, target.certSha256);
                verifyApk(activity, apk, target);

                emitProgress(DOWNLOAD_ID, "VortexMC v" + target.versionName,
                        "Ready", "Verified and ready to install", 1.0f, false, true);
                emitStatus("Ready to install · v" + target.versionName);
                emitNotification(
                        "app-update-ready",
                        "VortexMC v" + target.versionName + " ready",
                        "Downloaded and verified. Tap to install.",
                        "info",
                        "Install",
                        "install_update"
                );
                showReadyCard(activity, target);
            } catch (Exception e) {
                if (cancel.get()) {
                    emitProgress(DOWNLOAD_ID, "VortexMC Update", "Cancelled", "Download cancelled", 0f, false, true);
                    if (release != null) {
                        emitStatus("Update available · v" + release.versionName + " (" + formatSize(release.size) + ")");
                    } else {
                        emitStatus("Update cancelled");
                    }
                    dismissDialog(activity);
                } else {
                    String msg = e.getMessage();
                    String detail = (msg != null && !msg.trim().isEmpty()) ? msg : e.getClass().getSimpleName();
                    emitProgress(DOWNLOAD_ID, "VortexMC Update", "Failed", detail, 0f, false, true);
                    emitStatus("Update failed · " + detail);
                    showErrorCard(activity, release, detail);
                }
            } finally {
                if (activeCancel == cancel) {
                    activeCancel = null;
                }
                downloading.set(false);
            }
        });
    }

    /** Cooperatively cancels the active APK update download. */
    public static void cancelDownload() {
        AtomicBoolean cancel = activeCancel;
        if (cancel != null) {
            cancel.set(true);
        }
    }

    /** Re-verifies the downloaded APK and launches Android's installer (or install-permission settings). */
    public static void triggerInstall(Activity activity) {
        if (activity == null || BuildConfig.DEBUG || !BuildConfig.APPLICATION_ID.equals(PACKAGE)) return;
        Release release = pendingRelease;
        if (release == null) {
            startDownload(activity);
            return;
        }
        File apk = apkFile(activity, release);
        if (!apk.isFile() || apk.length() != release.size) {
            startDownload(activity);
            return;
        }
        CHECK_WORKER.execute(() -> {
            try {
                if (!release.sha256.equals(VerifiedDownload.hashFile(apk))) {
                    throw new SecurityException("Downloaded APK SHA-256 mismatch");
                }
                verifyInstalledCertificate(activity, release.certSha256);
                verifyApk(activity, apk, release);
            } catch (Exception e) {
                String msg = e.getMessage();
                String detail = (msg != null && !msg.trim().isEmpty()) ? msg : e.getClass().getSimpleName();
                emitStatus("Verification failed · " + detail);
                showErrorCard(activity, release, detail);
                return;
            }
            activity.runOnUiThread(() -> {
                if (activity.isFinishing() || activity.isDestroyed()) return;
                try {
                    if (Build.VERSION.SDK_INT >= 26 && !activity.getPackageManager().canRequestPackageInstalls()) {
                        showPermissionCard(activity, release);
                        return;
                    }
                    Uri uri = FileProvider.getUriForFile(activity, activity.getPackageName() + ".updates", apk);
                    Intent install = new Intent(Intent.ACTION_VIEW)
                            .setDataAndType(uri, "application/vnd.android.package-archive")
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                    dismissDialogImmediate();
                    activity.startActivity(install);
                } catch (Exception e) {
                    Toast.makeText(activity,
                            "Verified update is ready, but installer handoff is unavailable.",
                            Toast.LENGTH_LONG).show();
                }
            });
        });
    }

    private static Release fetchAndVerifyRelease(Activity activity) throws Exception {
        byte[] manifest = read(new URL(FEED));
        byte[] detached = read(new URL(FEED + ".sig"));
        if (!verify(manifest, detached)) {
            throw new SecurityException("Update manifest signature invalid");
        }
        Release release = Release.parse(new String(manifest, StandardCharsets.UTF_8));
        if (!release.validFor(activity)) {
            throw new SecurityException("No matching update for this ABI");
        }
        return release;
    }

    private static File apkFile(Activity activity, Release release) {
        return new File(activity.getCacheDir(), "updates/" + release.assetName);
    }

    private static boolean isCachedVerified(Activity activity, Release release) {
        File apk = apkFile(activity, release);
        if (!apk.isFile() || apk.length() != release.size) return false;
        try {
            return release.sha256.equals(VerifiedDownload.hashFile(apk));
        } catch (IOException e) {
            return false;
        }
    }

    private static void reportStatus(Consumer<String> onStatus, String text) {
        if (onStatus != null) onStatus.accept(text);
        emitStatus(text);
    }

    private static void emitStatus(String status) {
        Listener l = listener;
        if (l != null) l.onStatus(status);
    }

    private static void emitProgress(String id, String title, String stage, String detail,
                                     float fraction, boolean openPanel, boolean done) {
        Listener l = listener;
        if (l != null) l.onDownloadProgress(id, title, stage, detail, fraction, openPanel, done);
    }

    private static void emitNotification(String id, String title, String body, String level,
                                         String actionLabel, String actionOp) {
        Listener l = listener;
        if (l != null) l.onNotification(id, title, body, level, actionLabel, actionOp);
    }

    // -------------------------------------------------------------------------
    // Skylands Modal Card UI (programmatic, no XML, minSdk 28+)
    // -------------------------------------------------------------------------

    private static final class DialogViews {
        final TextView badge;
        final TextView headline;
        final TextView subtitle;
        final TextView body;
        final LinearLayout progressBox;
        final ProgressBar progressBar;
        final TextView percentText;
        final TextView detailText;
        final TextView errorText;
        final TextView secondaryBtn;
        final TextView primaryBtn;

        DialogViews(TextView badge, TextView headline, TextView subtitle, TextView body,
                    LinearLayout progressBox, ProgressBar progressBar, TextView percentText,
                    TextView detailText, TextView errorText,
                    TextView secondaryBtn, TextView primaryBtn) {
            this.badge = badge;
            this.headline = headline;
            this.subtitle = subtitle;
            this.body = body;
            this.progressBox = progressBox;
            this.progressBar = progressBar;
            this.percentText = percentText;
            this.detailText = detailText;
            this.errorText = errorText;
            this.secondaryBtn = secondaryBtn;
            this.primaryBtn = primaryBtn;
        }
    }

    private static DialogViews ensureDialog(Activity activity) {
        if (activeDialog != null && activeDialog.isShowing()
                && activeDialogActivity.get() == activity && activeViews != null) {
            return activeViews;
        }
        dismissDialogImmediate();

        Dialog dialog = new Dialog(activity);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        dialog.setCancelable(true);
        dialog.setCanceledOnTouchOutside(false);

        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable cardBg = new GradientDrawable();
        cardBg.setColor(COLOR_CARD_BG);
        cardBg.setCornerRadius(dp(activity, 22));
        cardBg.setStroke(dp(activity, 1), COLOR_CARD_BORDER);
        card.setBackground(cardBg);
        card.setPadding(dp(activity, 22), dp(activity, 22), dp(activity, 22), dp(activity, 20));

        // Top pill badge
        TextView badge = new TextView(activity);
        badge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        badge.setTypeface(Typeface.DEFAULT_BOLD);
        badge.setLetterSpacing(0.06f);
        badge.setPadding(dp(activity, 11), dp(activity, 5), dp(activity, 11), dp(activity, 5));
        LinearLayout.LayoutParams badgeLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        badgeLp.bottomMargin = dp(activity, 14);
        card.addView(badge, badgeLp);

        // Headline
        TextView headline = new TextView(activity);
        headline.setTextSize(TypedValue.COMPLEX_UNIT_SP, 20);
        headline.setTypeface(Typeface.DEFAULT_BOLD);
        headline.setTextColor(COLOR_HEADLINE);
        LinearLayout.LayoutParams headlineLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        headlineLp.bottomMargin = dp(activity, 6);
        card.addView(headline, headlineLp);

        // Subtitle
        TextView subtitle = new TextView(activity);
        subtitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        subtitle.setTextColor(COLOR_SUBTITLE);
        LinearLayout.LayoutParams subLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        subLp.bottomMargin = dp(activity, 14);
        card.addView(subtitle, subLp);

        // Body
        TextView body = new TextView(activity);
        body.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        body.setTextColor(COLOR_BODY);
        body.setLineSpacing(0f, 1.25f);
        LinearLayout.LayoutParams bodyLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        bodyLp.bottomMargin = dp(activity, 16);
        card.addView(body, bodyLp);

        // Progress box (hidden unless downloading/verifying)
        LinearLayout progressBox = new LinearLayout(activity);
        progressBox.setOrientation(LinearLayout.VERTICAL);
        progressBox.setVisibility(View.GONE);
        LinearLayout.LayoutParams pbBoxLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        pbBoxLp.bottomMargin = dp(activity, 18);

        ProgressBar progressBar = new ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal);
        progressBar.setMax(1000);
        progressBar.setIndeterminate(false);
        progressBar.setProgressDrawable(makeProgressDrawable(activity));
        LinearLayout.LayoutParams barLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, dp(activity, 10));
        barLp.bottomMargin = dp(activity, 10);
        progressBox.addView(progressBar, barLp);

        LinearLayout statsRow = new LinearLayout(activity);
        statsRow.setOrientation(LinearLayout.HORIZONTAL);
        statsRow.setGravity(Gravity.CENTER_VERTICAL);

        TextView detailText = new TextView(activity);
        detailText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        detailText.setTextColor(COLOR_SUBTITLE);
        LinearLayout.LayoutParams detailLp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        statsRow.addView(detailText, detailLp);

        TextView percentText = new TextView(activity);
        percentText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        percentText.setTypeface(Typeface.DEFAULT_BOLD);
        percentText.setTextColor(COLOR_AMBER);
        percentText.setGravity(Gravity.END);
        statsRow.addView(percentText, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));

        progressBox.addView(statsRow, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        card.addView(progressBox, pbBoxLp);

        // Inline error box
        TextView errorText = new TextView(activity);
        errorText.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        errorText.setTextColor(COLOR_RED);
        errorText.setVisibility(View.GONE);
        GradientDrawable errBg = new GradientDrawable();
        errBg.setColor(COLOR_RED_TINT);
        errBg.setCornerRadius(dp(activity, 12));
        errorText.setBackground(errBg);
        errorText.setPadding(dp(activity, 12), dp(activity, 10), dp(activity, 12), dp(activity, 10));
        LinearLayout.LayoutParams errLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        errLp.bottomMargin = dp(activity, 16);
        card.addView(errorText, errLp);

        // Buttons row
        LinearLayout buttons = new LinearLayout(activity);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        buttons.setGravity(Gravity.CENTER_VERTICAL);

        TextView secondaryBtn = makePillButton(activity, false);
        LinearLayout.LayoutParams secLp = new LinearLayout.LayoutParams(0, dp(activity, 46), 1f);
        secLp.rightMargin = dp(activity, 10);
        buttons.addView(secondaryBtn, secLp);

        TextView primaryBtn = makePillButton(activity, true);
        LinearLayout.LayoutParams priLp = new LinearLayout.LayoutParams(0, dp(activity, 46), 1f);
        buttons.addView(primaryBtn, priLp);

        card.addView(buttons, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));

        dialog.setContentView(card);
        dialog.setOnDismissListener(d -> {
            if (activeDialog == d) {
                activeDialog = null;
                activeViews = null;
                activeDialogActivity.clear();
            }
        });

        Window window = dialog.getWindow();
        if (window != null) {
            window.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            window.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
            WindowManager.LayoutParams attrs = window.getAttributes();
            attrs.dimAmount = 0.62f;
            DisplayMetrics dm = activity.getResources().getDisplayMetrics();
            attrs.width = Math.min((int) (dm.widthPixels * 0.90f), dp(activity, 420));
            attrs.height = WindowManager.LayoutParams.WRAP_CONTENT;
            window.setAttributes(attrs);
        }

        DialogViews views = new DialogViews(
                badge, headline, subtitle, body,
                progressBox, progressBar, percentText, detailText,
                errorText, secondaryBtn, primaryBtn
        );
        activeDialog = dialog;
        activeDialogActivity = new WeakReference<>(activity);
        activeViews = views;
        dialog.show();
        return views;
    }

    private static void showAvailableCard(Activity activity, Release release) {
        activity.runOnUiThread(() -> {
            if (activity.isFinishing() || activity.isDestroyed()) return;
            DialogViews v = ensureDialog(activity);
            applyBadge(activity, v.badge, "UPDATE AVAILABLE", COLOR_AMBER_TINT, COLOR_AMBER);
            v.headline.setText("VortexMC v" + release.versionName);
            v.subtitle.setText("Current v" + BuildConfig.VERSION_NAME + "  →  New v" + release.versionName
                    + "  ·  " + formatSize(release.size) + "  ·  Ed25519 verified");
            v.body.setVisibility(View.VISIBLE);
            v.body.setText("Downloads inside VortexMC with live progress, then verifies SHA-256 and signing certificate before installing.");
            v.progressBox.setVisibility(View.GONE);
            v.errorText.setVisibility(View.GONE);
            v.secondaryBtn.setText("Later");
            v.secondaryBtn.setOnClickListener(view -> dismissDialogImmediate());
            v.primaryBtn.setText("Download Update");
            v.primaryBtn.setOnClickListener(view -> startDownload(activity));
        });
    }

    private static void showDownloadingCard(Activity activity, Release release, float fraction, String detail) {
        activity.runOnUiThread(() -> {
            if (activity.isFinishing() || activity.isDestroyed()) return;
            DialogViews v = ensureDialog(activity);
            applyBadge(activity, v.badge, "DOWNLOADING UPDATE", COLOR_AMBER_TINT, COLOR_AMBER);
            v.headline.setText("VortexMC v" + release.versionName);
            v.subtitle.setText("Current v" + BuildConfig.VERSION_NAME + "  →  New v" + release.versionName
                    + "  ·  " + formatSize(release.size));
            v.body.setVisibility(View.GONE);
            v.errorText.setVisibility(View.GONE);
            v.progressBox.setVisibility(View.VISIBLE);
            if (fraction >= 0f) {
                v.progressBar.setIndeterminate(false);
                v.progressBar.setProgress(Math.round(Math.min(1f, fraction) * 1000f));
                v.percentText.setText(Math.round(Math.min(1f, fraction) * 100f) + "%");
            }
            if (detail != null && !detail.isEmpty()) {
                v.detailText.setText(detail);
            }
            v.secondaryBtn.setText("Hide");
            v.secondaryBtn.setOnClickListener(view -> dismissDialogImmediate());
            v.primaryBtn.setText("Cancel");
            v.primaryBtn.setOnClickListener(view -> cancelDownload());
        });
    }

    private static void updateDownloadingCard(Activity activity, float fraction, String pctText, String detail) {
        activity.runOnUiThread(() -> {
            if (activeDialog == null || !activeDialog.isShowing() || activeViews == null) return;
            activeViews.progressBox.setVisibility(View.VISIBLE);
            activeViews.progressBar.setIndeterminate(false);
            activeViews.progressBar.setProgress(Math.round(Math.min(1f, Math.max(0f, fraction)) * 1000f));
            activeViews.percentText.setText(pctText);
            activeViews.detailText.setText(detail);
        });
    }

    private static void updateVerifyingCard(Activity activity, Release release) {
        activity.runOnUiThread(() -> {
            if (activeDialog == null || !activeDialog.isShowing() || activeViews == null) return;
            applyBadge(activity, activeViews.badge, "VERIFYING", COLOR_AMBER_TINT, COLOR_AMBER);
            activeViews.headline.setText("VortexMC v" + release.versionName);
            activeViews.progressBox.setVisibility(View.VISIBLE);
            activeViews.progressBar.setIndeterminate(false);
            activeViews.progressBar.setProgress(980);
            activeViews.percentText.setText("98%");
            activeViews.detailText.setText("Verifying SHA-256 & APK signature…");
        });
    }

    private static void showReadyCard(Activity activity, Release release) {
        activity.runOnUiThread(() -> {
            if (activity.isFinishing() || activity.isDestroyed()) return;
            DialogViews v = ensureDialog(activity);
            applyBadge(activity, v.badge, "✓ SHA-256 & SIGNING CERTIFICATE VERIFIED", COLOR_GREEN_TINT, COLOR_GREEN);
            v.headline.setText("VortexMC v" + release.versionName);
            v.subtitle.setText("Current v" + BuildConfig.VERSION_NAME + "  →  New v" + release.versionName
                    + "  ·  " + formatSize(release.size));
            v.body.setVisibility(View.VISIBLE);
            v.body.setText("The update APK has been downloaded and verified. Tap Install Now to open the Android package installer.");
            v.progressBox.setVisibility(View.GONE);
            v.errorText.setVisibility(View.GONE);
            v.secondaryBtn.setText("Later");
            v.secondaryBtn.setOnClickListener(view -> dismissDialogImmediate());
            v.primaryBtn.setText("Install Now");
            v.primaryBtn.setOnClickListener(view -> triggerInstall(activity));
        });
    }

    private static void showErrorCard(Activity activity, Release release, String message) {
        activity.runOnUiThread(() -> {
            if (activity.isFinishing() || activity.isDestroyed()) return;
            DialogViews v = ensureDialog(activity);
            applyBadge(activity, v.badge, "UPDATE FAILED", COLOR_RED_TINT, COLOR_RED);
            v.headline.setText(release != null ? "VortexMC v" + release.versionName : "VortexMC Update");
            v.subtitle.setText("Could not complete the update.");
            v.body.setVisibility(View.GONE);
            v.progressBox.setVisibility(View.GONE);
            v.errorText.setVisibility(View.VISIBLE);
            v.errorText.setText(message);
            v.secondaryBtn.setText("Close");
            v.secondaryBtn.setOnClickListener(view -> dismissDialogImmediate());
            v.primaryBtn.setText("Retry");
            v.primaryBtn.setOnClickListener(view -> startDownload(activity));
        });
    }

    private static void showPermissionCard(Activity activity, Release release) {
        DialogViews v = ensureDialog(activity);
        applyBadge(activity, v.badge, "PERMISSION REQUIRED", COLOR_AMBER_TINT, COLOR_AMBER);
        v.headline.setText("Allow app installs");
        v.subtitle.setText("VortexMC v" + release.versionName + " is verified and ready.");
        v.body.setVisibility(View.VISIBLE);
        v.body.setText("Enable 'Allow from this source' in Android Settings so VortexMC can install the verified update.");
        v.progressBox.setVisibility(View.GONE);
        v.errorText.setVisibility(View.GONE);
        v.secondaryBtn.setText("Install Now");
        v.secondaryBtn.setOnClickListener(view -> triggerInstall(activity));
        v.primaryBtn.setText("Open Settings");
        v.primaryBtn.setOnClickListener(view -> {
            try {
                Intent settings = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:" + activity.getPackageName()));
                activity.startActivity(settings);
            } catch (Exception e) {
                Toast.makeText(activity, "Open Settings → Apps → Special access → Install unknown apps.", Toast.LENGTH_LONG).show();
            }
        });
    }

    private static void dismissDialog(Activity activity) {
        activity.runOnUiThread(AndroidUpdates::dismissDialogImmediate);
    }

    private static void dismissDialogImmediate() {
        Dialog d = activeDialog;
        activeDialog = null;
        activeViews = null;
        activeDialogActivity.clear();
        if (d != null) {
            try {
                if (d.isShowing()) d.dismiss();
            } catch (Exception ignored) {
            }
        }
    }

    private static void applyBadge(Activity activity, TextView badge, String text, int bgColor, int textColor) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setCornerRadius(dp(activity, 999));
        badge.setBackground(bg);
        badge.setTextColor(textColor);
        badge.setText(text);
    }

    private static TextView makePillButton(Activity activity, boolean primary) {
        TextView btn = new TextView(activity);
        btn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        btn.setTypeface(primary ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
        btn.setGravity(Gravity.CENTER);
        btn.setSingleLine(true);
        btn.setClickable(true);
        btn.setFocusable(true);
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(activity, 14));
        if (primary) {
            bg.setColor(COLOR_AMBER);
            btn.setTextColor(COLOR_AMBER_TEXT_ON_SOLID);
        } else {
            bg.setColor(COLOR_SECONDARY_BG);
            bg.setStroke(dp(activity, 1), COLOR_SECONDARY_BORDER);
            btn.setTextColor(COLOR_SECONDARY_TEXT);
        }
        btn.setBackground(bg);
        return btn;
    }

    private static Drawable makeProgressDrawable(Activity activity) {
        float radius = dp(activity, 6);
        GradientDrawable track = new GradientDrawable();
        track.setColor(COLOR_TRACK);
        track.setCornerRadius(radius);

        GradientDrawable fill = new GradientDrawable();
        fill.setColor(COLOR_AMBER);
        fill.setCornerRadius(radius);

        ClipDrawable clip = new ClipDrawable(fill, Gravity.START, ClipDrawable.HORIZONTAL);
        LayerDrawable layers = new LayerDrawable(new Drawable[]{ track, clip });
        layers.setId(0, android.R.id.background);
        layers.setId(1, android.R.id.progress);
        return layers;
    }

    private static int dp(Activity activity, int value) {
        return Math.round(TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP, value, activity.getResources().getDisplayMetrics()));
    }

    private static String formatSize(long bytes) {
        if (bytes < 1024L) return bytes + " B";
        double kb = bytes / 1024.0;
        if (kb < 1024.0) return String.format(Locale.ROOT, "%.1f KB", kb);
        double mb = kb / 1024.0;
        if (mb < 1024.0) return String.format(Locale.ROOT, "%.1f MB", mb);
        return String.format(Locale.ROOT, "%.2f GB", mb / 1024.0);
    }

    // -------------------------------------------------------------------------
    // Cryptographic & APK verification (preserved for AndroidUpdatesTest)
    // -------------------------------------------------------------------------

    static boolean verify(byte[] message, byte[] detached) throws Exception {
        try {
            byte[] key = Base64.getDecoder().decode(PUBLIC_KEY);
            if (key.length != Ed25519PublicKeyParameters.KEY_SIZE) return false;
            byte[] sig = Base64.getMimeDecoder().decode(detached);
            Ed25519Signer verifier = new Ed25519Signer();
            verifier.init(false, new Ed25519PublicKeyParameters(key, 0));
            verifier.update(message, 0, message.length);
            return verifier.verifySignature(sig);
        } catch (IllegalArgumentException e) { return false; }
    }

    static final class Release {
        final String packageName, abi, versionName, url, sha256, certSha256, assetName;
        final String channel;
        final long versionCode, size;
        final int schema;
        Release(JSONObject json) throws Exception {
            schema = json.getInt("schema"); channel = json.getString("channel");
            packageName = json.getString("packageName"); abi = json.getString("abi");
            versionName = json.getString("versionName"); url = json.getString("url");
            sha256 = json.getString("sha256").toLowerCase(Locale.ROOT);
            certSha256 = json.getString("certificateSha256").toLowerCase(Locale.ROOT);
            versionCode = json.getLong("versionCode"); size = json.getLong("size");
            assetName = json.getString("assetName");
        }
        boolean validFor(Activity activity) throws Exception {
            String abiNow = Build.SUPPORTED_ABIS.length == 0 ? "" : Build.SUPPORTED_ABIS[0];
            return validFor(abiNow);
        }
        boolean validFor(String abiNow) {
            String expected = "https://github.com/" + REPO + "/releases/download/android-v" + versionName + "/" + assetName;
            return schema == 1 && "android-stable".equals(channel)
                    && PACKAGE.equals(packageName) && abiNow.equals(abi) && versionCode > 0
                    && versionCode <= Integer.MAX_VALUE && size > 0 && size <= 1_500_000_000L
                    && sha256.matches("[0-9a-f]{64}") && certSha256.matches("[0-9a-f]{64}")
                    && versionName.matches("[0-9]+\\.[0-9]+\\.[0-9]+")
                    && assetName.equals("VortexMC-android-" + abi + "-v" + versionName + ".apk")
                    && expected.equals(url);
        }
        static Release parse(String json) throws Exception { return new Release(new JSONObject(json)); }
    }

    private static long appVersion(Activity a) throws Exception {
        PackageInfo p = a.getPackageManager().getPackageInfo(a.getPackageName(), 0);
        return Build.VERSION.SDK_INT >= 28 ? p.getLongVersionCode() : p.versionCode;
    }

    private static void verifyApk(Activity a, File apk, Release release) throws Exception {
        PackageManager pm = a.getPackageManager();
        PackageInfo info = pm.getPackageArchiveInfo(apk.getAbsolutePath(), Build.VERSION.SDK_INT >= 28
                ? PackageManager.GET_SIGNING_CERTIFICATES : PackageManager.GET_SIGNATURES);
        if (info == null || !PACKAGE.equals(info.packageName)
                || info.versionName == null || !release.versionName.equals(info.versionName)
                || (Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode) != release.versionCode)
            throw new SecurityException("APK package or version mismatch");
        android.content.pm.Signature[] certs = Build.VERSION.SDK_INT >= 28
                ? info.signingInfo.getApkContentsSigners() : info.signatures;
        if (certs == null || certs.length == 0 || !release.certSha256.equals(hex(MessageDigest.getInstance("SHA-256").digest(certs[0].toByteArray()))))
            throw new SecurityException("APK certificate mismatch");
        try (ZipFile zip = new ZipFile(apk)) {
            String libPrefix = "lib/" + release.abi + "/";
            boolean hasNativeLibrary = zip.stream().anyMatch(entry -> !entry.isDirectory() && entry.getName().startsWith(libPrefix));
            if (!hasNativeLibrary) throw new SecurityException("APK ABI mismatch");
        }
    }

    private static void verifyInstalledCertificate(Activity a, String expectedCert) throws Exception {
        PackageInfo installed = a.getPackageManager().getPackageInfo(a.getPackageName(), Build.VERSION.SDK_INT >= 28
                ? PackageManager.GET_SIGNING_CERTIFICATES : PackageManager.GET_SIGNATURES);
        android.content.pm.Signature[] current = Build.VERSION.SDK_INT >= 28
                ? installed.signingInfo.getApkContentsSigners() : installed.signatures;
        if (current == null || current.length == 0 || !expectedCert.equals(
                hex(MessageDigest.getInstance("SHA-256").digest(current[0].toByteArray()))))
            throw new SecurityException("Update signer differs from installed app");
    }

    private static byte[] read(URL url) throws Exception {
        URL current = url;
        for (int redirects = 0; redirects <= 4; redirects++) {
            if (!"https".equals(current.getProtocol()) || current.getUserInfo() != null
                    || !(current.getHost().equals("github.com") || current.getHost().equals("release-assets.githubusercontent.com")))
                throw new SecurityException("Unexpected feed host");
            HttpURLConnection c = (HttpURLConnection) current.openConnection();
            c.setConnectTimeout(10000);
            c.setReadTimeout(15000);
            c.setInstanceFollowRedirects(false);
            c.setRequestProperty("User-Agent", "VortexMC-Android");
            try {
                int status = c.getResponseCode();
                if (status == 302 || status == 301 || status == 307 || status == 308) {
                    if (redirects == 4 || c.getHeaderField("Location") == null) throw new SecurityException("Invalid feed redirect");
                    current = new URL(current, c.getHeaderField("Location"));
                    continue;
                }
                if (status != HttpURLConnection.HTTP_OK) throw new SecurityException("Feed request failed");
                try (InputStream in = c.getInputStream(); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                    byte[] b = new byte[4096];
                    int n;
                    while ((n = in.read(b)) != -1) {
                        if (out.size() + n > 65536) throw new SecurityException("Feed is too large");
                        out.write(b, 0, n);
                    }
                    return out.toByteArray();
                }
            } finally { c.disconnect(); }
        }
        throw new SecurityException("Too many feed redirects");
    }

    private static String hex(byte[] bytes) {
        StringBuilder b = new StringBuilder();
        for (byte x : bytes) b.append(String.format(Locale.ROOT, "%02x", x & 255));
        return b.toString();
    }
}
