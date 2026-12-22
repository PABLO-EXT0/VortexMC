package space.vortexmc.client.title;

import com.mojang.authlib.minecraft.BanDetails;
import net.fabricmc.loader.api.FabricLoader;
import com.mojang.realmsclient.RealmsMainScreen;
import com.mojang.realmsclient.gui.screens.RealmsNotificationsScreen;
import net.minecraft.SharedConstants;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.CommonButtons;
import net.minecraft.client.gui.components.LogoRenderer;
import net.minecraft.client.gui.components.PlainTextButton;
import net.minecraft.client.gui.components.FriendsButton;
import net.minecraft.client.gui.components.Renderable;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.CreditsAndAttributionScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.friends.FriendsOverlayScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.multiplayer.SafetyScreen;
import net.minecraft.client.gui.screens.options.AccessibilityOptionsScreen;
import net.minecraft.client.gui.screens.options.LanguageSelectScreen;
import net.minecraft.client.gui.screens.options.OnlineOptionsScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.resources.language.I18n;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Util;
import org.jspecify.annotations.Nullable;
import space.vortexmc.client.hud.HudFeature;
import space.vortexmc.client.speedtest.SpeedTestFeature;
import space.vortexmc.client.ui.VxButton;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.mixin.title.TitleScreenAccessor;
import space.vortexmc.client.ui.VxTheme;

/**
 * The Vortex title screen: today's wallpaper, a left-hand menu column and the vanilla corner buttons.
 *
 * <p>Swapped in by {@link GuiTitleScreenMixin} for exactly a vanilla {@link TitleScreen}. It keeps the vanilla
 * behaviour that matters: the intro fade, the Realms notifications, the same disabled reasons, the copyright link and
 * the version line. Demo mode keeps the vanilla screen.
 *
 * <p>Motion (a slow drift and a mouse parallax) is switched off when the panorama speed option is 0.
 */
public final class VortexTitleScreen extends TitleScreen {
    /** Dev-only override: {@code -Dvortexclient.wallpaper=lakeside} picks a wallpaper instead of today's. */
    static final String WALLPAPER_PROPERTY = "vortexclient.wallpaper";

    private static final float ZOOM = 1.06F;
    private static final double DRIFT_LOOP_SECONDS = 60.0;
    private static final float PARALLAX_STRENGTH = 0.35F;
    private static final float PARALLAX_EASE_PER_SECOND = 4.0F;
    private static final int INTRO_FADE_MILLIS = 2000;
    private static final int ENTRANCE_MILLIS = 250;
    private static final int ENTRANCE_STAGGER_MILLIS = 40;
    private static final int ENTRANCE_SLIDE_PX = 8;
    private static final int GRADIENT_STRIP = 2;
    private static final int TITLE_LINE_HEIGHT = 14;
    private static final int TITLE_NUDGE = 8;

    private static final int COLUMN_X = 40;
    private static final int COLUMN_X_NARROW = 16;
    private static final int COLUMN_MAX_WIDTH = 200;
    private static final int COLUMN_GAP = 6;
    private static final int CORNER_ICON = 20;
    private static final int CORNER_MARGIN = 6;

    // Entrance slots: each one fades and slides in with its own stagger.
    private static final int SLOT_BRAND = 0;
    private static final int SLOT_SUBLINE = 1;
    private static final int SLOT_SINGLEPLAYER = 2;
    private static final int SLOT_MULTIPLAYER = 3;
    private static final int SLOT_REALMS = 4;
    private static final int SLOT_MOVE_HUD = 5;
    private static final int SLOT_SPEED_TEST = 6;
    private static final int SLOT_OPTIONS = 7;
    private static final int SLOT_QUIT = 8;
    private static final int SLOT_FRIENDS = 9;
    private static final int SLOT_LANGUAGE = 10;
    private static final int SLOT_ACCESSIBILITY = 11;
    private static final int SLOTS = 12;

    private static final Component COPYRIGHT_TEXT = Component.translatable("title.credits");

    private final VxTheme.Wallpaper wallpaper;
    private final int accent;
    /** The line under the brand, "Client trial" and this client's version from its mod metadata. */
    private final String trialLine;
    private int columnX;
    private int bottomReserve;
    private int versionY;
    private int brandSize;
    private @Nullable FriendsButton friendsButton;

    // Vanilla intro fade, copied from the vanilla screen and run here because the vanilla one is not used.
    private boolean introFading;
    private long introStartMillis;

    private @Nullable RealmsNotificationsScreen realmsNotifications;
    private final AbstractWidget[] slots = new AbstractWidget[SLOTS];
    private final int[] baseY = new int[SLOTS];
    private long entranceStartNanos;

    private long motionStartNanos;
    private long lastFrameNanos;
    private float parallaxX;
    private float parallaxY;
    private float driftX;
    private float driftY;

    public VortexTitleScreen(boolean fading, @Nullable LogoRenderer logoRenderer) {
        super(fading, logoRenderer);
        this.introFading = fading;
        this.wallpaper = chosenWallpaper();
        this.accent = wallpaper.accent();
        this.trialLine = Component.translatable("vortexclient.title.client_trial", clientVersion()).getString();
    }

    /** This client's version as written in its fabric.mod.json, or an empty string if the mod is not found. */
    private static String clientVersion() {
        return FabricLoader.getInstance().getModContainer(VxDraw.NAMESPACE)
            .map(container -> container.getMetadata().getVersion().getFriendlyString())
            .orElse("");
    }

    /**
     * Returns the Vortex title screen in place of a vanilla {@link TitleScreen}, and any other screen unchanged.
     * Subclasses of TitleScreen from other mods are left alone, as is the vanilla screen in demo mode.
     */
    public static @Nullable Screen wrap(@Nullable Screen screen) {
        if (screen == null || screen.getClass() != TitleScreen.class) {
            return screen;
        }
        if (Minecraft.getInstance().isDemo()) {
            return screen;
        }
        TitleScreenAccessor vanilla = (TitleScreenAccessor) screen;
        return new VortexTitleScreen(vanilla.vortexclient$isFading(), vanilla.vortexclient$logoRenderer());
    }

    static VxTheme.Wallpaper chosenWallpaper() {
        String name = System.getProperty(WALLPAPER_PROPERTY);
        if (name != null) {
            for (VxTheme.Wallpaper candidate : VxTheme.Wallpaper.values()) {
                if (candidate.fileName().equals(name)) {
                    return candidate;
                }
            }
        }
        return VxTheme.today();
    }

    // ---- lifecycle -------------------------------------------------------------------------------

    @Override
    protected void init() {
        if (this.realmsNotifications == null) {
            this.realmsNotifications = new RealmsNotificationsScreen();
        }
        this.realmsNotifications.init(this.width, this.height);

        for (int i = 0; i < SLOTS; i++) {
            this.slots[i] = null;
        }
        // On a narrow window the version and the copyright cannot share the bottom row: the version moves up a row
        // and the menu column keeps clear of it.
        int copyrightWidth = this.font.width(COPYRIGHT_TEXT);
        boolean stacked = this.width < VxDraw.width(versionText()) + copyrightWidth + 24;
        this.bottomReserve = stacked ? 12 : 0;
        this.versionY = this.height - (stacked ? 20 : 10);
        layoutAndCreateWidgets();
    }

    private void layoutAndCreateWidgets() {
        boolean compact = this.height < 236;
        int brandH = compact ? 20 : 24;
        int gapAfterBrand = 4;
        int sublineH = VxDraw.UI_LINE_HEIGHT;
        int gapBeforeMenu = compact ? 12 : 22;
        int gapSmall = compact ? 4 : 6;
        int gapQuiet = compact ? 8 : 14;
        int primaryH = compact ? 22 : 26;
        int buttonH = compact ? 18 : 22;
        int quietH = compact ? 18 : 20;

        int colX = this.width < 300 ? COLUMN_X_NARROW : COLUMN_X;
        this.columnX = colX;
        this.brandSize = brandH;
        int colW = Math.max(120, Math.min(COLUMN_MAX_WIDTH, this.width - colX - 16));
        int halfW = (colW - COLUMN_GAP) / 2;
        int halfRightW = colW - COLUMN_GAP - halfW;

        int total = brandH + gapAfterBrand + sublineH + gapBeforeMenu
            + primaryH + gapSmall + buttonH + gapSmall + buttonH + gapSmall + buttonH + gapQuiet + quietH;
        int top = Math.max(8, (this.height - this.bottomReserve - total) / 2);

        int y = top;
        this.baseY[SLOT_BRAND] = y;
        y += brandH + gapAfterBrand;
        this.baseY[SLOT_SUBLINE] = y;
        y += sublineH + gapBeforeMenu;

        // Singleplayer, the primary action.
        VxButton singleplayer = new VxButton(colX, y, colW, primaryH,
            Component.translatable("menu.singleplayer"), VxButton.Style.PRIMARY, this.accent,
            button -> this.minecraft.gui.setScreen(new SelectWorldScreen(this)))
            .leftAligned(true);
        place(SLOT_SINGLEPLAYER, singleplayer, y);
        y += primaryH + gapSmall;

        // Multiplayer, with the vanilla disabled reason and tooltip.
        Component multiplayerDisabled = multiplayerDisabledReason();
        boolean multiplayerAllowed = multiplayerDisabled == null;
        VxButton multiplayer = glass(colX, y, colW, buttonH, Component.translatable("menu.multiplayer"),
            button -> {
                Screen screen = this.minecraft.options.skipMultiplayerWarning
                    ? new JoinMultiplayerScreen(this)
                    : new SafetyScreen(this);
                this.minecraft.gui.setScreen(screen);
            });
        multiplayer.active = multiplayerAllowed;
        multiplayer.setTooltip(multiplayerDisabled != null ? Tooltip.create(multiplayerDisabled) : null);
        place(SLOT_MULTIPLAYER, multiplayer, y);
        y += buttonH + gapSmall;

        // Realms, with the same disabled reason as multiplayer, as in vanilla.
        VxButton realms = glass(colX, y, colW, buttonH, Component.translatable("vortexclient.title.realms"),
            button -> this.minecraft.gui.setScreen(new RealmsMainScreen(this)));
        realms.active = multiplayerAllowed;
        realms.setTooltip(multiplayerDisabled != null ? Tooltip.create(multiplayerDisabled) : null);
        place(SLOT_REALMS, realms, y);
        y += buttonH + gapSmall;

        // Mod tools: the HUD editor and the speed test, side by side.
        VxButton moveHud = glass(colX, y, halfW, buttonH, Component.translatable("vortexclient.title.move_hud"),
            button -> HudFeature.openEditor(this));
        place(SLOT_MOVE_HUD, moveHud, y);
        VxButton speedTest = glass(colX + halfW + COLUMN_GAP, y, halfRightW, buttonH,
            Component.translatable("vortexclient.title.speed_test"),
            button -> SpeedTestFeature.open(this));
        place(SLOT_SPEED_TEST, speedTest, y);
        y += buttonH + gapQuiet;

        // The quiet row: options and quit.
        VxButton options = quiet(colX, y, halfW, quietH, Component.translatable("vortexclient.title.options"),
            button -> this.minecraft.gui.setScreen(new OptionsScreen(this, this.minecraft.options)));
        place(SLOT_OPTIONS, options, y);
        VxButton quit = quiet(colX + halfW + COLUMN_GAP, y, halfRightW, quietH, Component.translatable("menu.quit"),
            button -> this.minecraft.getReportingContext().draftReportHandled(this.minecraft, this, this.minecraft::stop, true));
        place(SLOT_QUIT, quit, y);

        // Corner icons, as in vanilla: friends, language, accessibility, from left to right.
        int iconY = CORNER_MARGIN;
        int accessibilityX = this.width - CORNER_MARGIN - CORNER_ICON;
        int languageX = accessibilityX - CORNER_ICON - 4;
        int friendsX = languageX - CORNER_ICON - 4;
        FriendsButton friends = CommonButtons.friends(
            CORNER_ICON,
            button -> OnlineOptionsScreen.confirmFriendsListEnabled(
                this.minecraft, () -> this.minecraft.gui.setScreen(new FriendsOverlayScreen(this.minecraft, this)), this
            ),
            !this.minecraft.isDemo() && !this.minecraft.isOfflineDeveloperMode()
        );
        friends.setPosition(friendsX, iconY);
        this.addRenderableWidget(friends);
        this.slots[SLOT_FRIENDS] = friends;
        this.friendsButton = friends;
        this.baseY[SLOT_FRIENDS] = iconY;

        SpriteIconButton language = CommonButtons.language(
            CORNER_ICON,
            button -> this.minecraft.gui.setScreen(new LanguageSelectScreen(this, this.minecraft.options, this.minecraft.getLanguageManager())),
            true
        );
        language.setPosition(languageX, iconY);
        this.addRenderableWidget(language);
        this.slots[SLOT_LANGUAGE] = language;
        this.baseY[SLOT_LANGUAGE] = iconY;

        SpriteIconButton accessibility = CommonButtons.accessibility(
            CORNER_ICON,
            button -> this.minecraft.gui.setScreen(new AccessibilityOptionsScreen(this, this.minecraft.options)),
            true
        );
        accessibility.setPosition(accessibilityX, iconY);
        this.addRenderableWidget(accessibility);
        this.slots[SLOT_ACCESSIBILITY] = accessibility;
        this.baseY[SLOT_ACCESSIBILITY] = iconY;

        // Bottom line: the copyright link on the right. The version text on the left is drawn in extractRenderState.
        int copyrightWidth = this.font.width(COPYRIGHT_TEXT);
        this.addRenderableWidget(new PlainTextButton(
            this.width - copyrightWidth - 2, this.height - 10, copyrightWidth, 10, COPYRIGHT_TEXT,
            button -> this.minecraft.gui.setScreen(new CreditsAndAttributionScreen(this)), this.font
        ));
    }

    private void place(int slot, AbstractWidget widget, int y) {
        widget.setPosition(widget.getX(), y);
        this.addRenderableWidget(widget);
        this.slots[slot] = widget;
        this.baseY[slot] = y;
    }

    private VxButton glass(int x, int y, int w, int h, Component label, VxButton.OnPress action) {
        return new VxButton(x, y, w, h, label, VxButton.Style.GLASS, this.accent, action).leftAligned(true);
    }

    private VxButton quiet(int x, int y, int w, int h, Component label, VxButton.OnPress action) {
        return new VxButton(x, y, w, h, label, VxButton.Style.QUIET, this.accent, action).leftAligned(true);
    }

    /** The same reason vanilla gives for a disabled multiplayer button, or null when it is allowed. */
    private @Nullable Component multiplayerDisabledReason() {
        if (this.minecraft.allowsMultiplayer()) {
            return null;
        } else if (this.minecraft.isNameBanned()) {
            return Component.translatable("title.multiplayer.disabled.banned.name");
        } else {
            BanDetails ban = this.minecraft.multiplayerBan();
            if (ban != null) {
                return ban.expires() != null
                    ? Component.translatable("title.multiplayer.disabled.banned.temporary")
                    : Component.translatable("title.multiplayer.disabled.banned.permanent");
            }
            return Component.translatable("title.multiplayer.disabled");
        }
    }

    @Override
    public void tick() {
        super.tick();
        if (this.friendsButton != null && this.minecraft.getPlayerSocialManager().isFriendListEnabled()) {
            this.friendsButton.refreshIncomingRequestCount();
        }
        if (this.realmsNotifications != null) {
            this.realmsNotifications.tick();
        }
    }

    @Override
    public void added() {
        super.added();
        if (this.realmsNotifications != null) {
            this.realmsNotifications.added();
        }
    }

    @Override
    public void removed() {
        super.removed();
        if (this.realmsNotifications != null) {
            this.realmsNotifications.removed();
        }
    }

    // ---- drawing ---------------------------------------------------------------------------------

    @Override
    public void extractBackground(GuiGraphicsExtractor graphics) {
        stepMotion(graphics.mouseX(), graphics.mouseY());
        VxDraw.wallpaper(graphics, this.wallpaper, this.width, this.height, ZOOM, this.driftX, this.driftY);
        extractLeftShade(graphics);
        extractBottomShade(graphics);
    }

    /** Deep shade on the left, 80% at the edge fading to nothing, so the menu text reads on every wallpaper. */
    private void extractLeftShade(GuiGraphicsExtractor graphics) {
        int shadeW = Math.min(this.width, Math.max(COLUMN_X + COLUMN_MAX_WIDTH + 100, Math.round(this.width * 0.8F)));
        for (int x = 0; x < shadeW; x += GRADIENT_STRIP) {
            float t = (x + GRADIENT_STRIP / 2F) / shadeW;
            float alpha = 0.8F * (1F - VxDraw.smoothstep(t));
            graphics.fill(x, 0, Math.min(shadeW, x + GRADIENT_STRIP), this.height, VxDraw.withAlpha(VxTheme.DEEP, alpha));
        }
    }

    /** A slight shade over the bottom fifth, where the version and copyright lines sit. */
    private void extractBottomShade(GuiGraphicsExtractor graphics) {
        int shadeTop = Math.round(this.height * 0.8F);
        int shadeH = this.height - shadeTop;
        for (int y = shadeTop; y < this.height; y += GRADIENT_STRIP) {
            float t = (y + GRADIENT_STRIP / 2F - shadeTop) / shadeH;
            float alpha = 0.45F * VxDraw.smoothstep(t);
            graphics.fill(0, y, this.width, Math.min(this.height, y + GRADIENT_STRIP), VxDraw.withAlpha(VxTheme.DEEP, alpha));
        }
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics) {
        long nowMillis = Util.getMillis();
        float widgetFade = introFade(nowMillis);

        long nowNanos = System.nanoTime();
        if (this.entranceStartNanos == 0L) {
            this.entranceStartNanos = nowNanos;
        }
        float sinceEntrance = (nowNanos - this.entranceStartNanos) / 1_000_000F;
        for (int slot = 0; slot < SLOTS; slot++) {
            float progress = VxDraw.smoothstep((sinceEntrance - slot * ENTRANCE_STAGGER_MILLIS) / ENTRANCE_MILLIS);
            float alpha = progress * widgetFade;
            AbstractWidget widget = this.slots[slot];
            if (widget != null) {
                widget.setAlpha(alpha);
                widget.setY(this.baseY[slot] + Math.round((1F - progress) * ENTRANCE_SLIDE_PX));
            }
        }

        float brandAlpha = entranceAlpha(SLOT_BRAND, sinceEntrance) * widgetFade;
        float sublineAlpha = entranceAlpha(SLOT_SUBLINE, sinceEntrance) * widgetFade;
        extractBrand(graphics, brandAlpha, sublineAlpha);

        for (GuiEventListener child : this.children()) {
            if (child instanceof Renderable renderable) {
                renderable.extractRenderState(graphics);
            }
        }

        extractVersion(graphics, widgetFade);
    }

    private float entranceAlpha(int slot, float sinceEntrance) {
        return VxDraw.smoothstep((sinceEntrance - slot * ENTRANCE_STAGGER_MILLIS) / ENTRANCE_MILLIS);
    }

    private void extractBrand(GuiGraphicsExtractor graphics, float brandAlpha, float sublineAlpha) {
        int x = this.columnX;
        int brandY = this.baseY[SLOT_BRAND] + Math.round((1F - brandAlpha) * ENTRANCE_SLIDE_PX);
        VxDraw.swirl(graphics, x, brandY, this.brandSize, VxDraw.scaleAlpha(this.accent, brandAlpha));
        // The title font sits high in its line box and the swirl's body sits low in its square, so the nudge centres them.
        int titleY = brandY + (this.brandSize - TITLE_LINE_HEIGHT) / 2 + TITLE_NUDGE;
        VxDraw.title(graphics, Component.translatable("vortexclient.title.brand").getString(), x + this.brandSize + 8, titleY,
            VxDraw.scaleAlpha(VxTheme.INK, brandAlpha));

        int sublineY = this.baseY[SLOT_SUBLINE] + Math.round((1F - sublineAlpha) * ENTRANCE_SLIDE_PX);
        VxDraw.text(graphics, this.trialLine, x, sublineY, VxDraw.scaleAlpha(VxTheme.MUTED, sublineAlpha));
    }

    private void extractVersion(GuiGraphicsExtractor graphics, float widgetFade) {
        VxDraw.text(graphics, versionText(), 2, this.versionY, VxDraw.scaleAlpha(VxTheme.MUTED, widgetFade));
    }

    /** The version line as vanilla words it, with the modded tag when mods are loaded. */
    private static String versionText() {
        String text = "Minecraft " + SharedConstants.getCurrentVersion().name();
        if (Minecraft.checkModStatus().shouldReportAsModified()) {
            text = text + I18n.get("menu.modded");
        }
        return text;
    }

    /** The vanilla intro: the widgets fade in over two seconds, from the second half of the fade on. */
    private float introFade(long nowMillis) {
        if (this.introStartMillis == 0L && this.introFading) {
            this.introStartMillis = nowMillis;
        }
        if (!this.introFading) {
            return 1F;
        }
        float fade = (nowMillis - this.introStartMillis) / (float) INTRO_FADE_MILLIS;
        if (fade > 1F) {
            this.introFading = false;
            return 1F;
        }
        return clampUnit((fade - 0.5F) / 0.5F);
    }

    // ---- motion ----------------------------------------------------------------------------------

    /** Advances the drift and the eased mouse parallax by real time. Both stay still when panorama speed is 0. */
    private void stepMotion(int mouseX, int mouseY) {
        long now = System.nanoTime();
        if (this.motionStartNanos == 0L) {
            this.motionStartNanos = now;
            this.lastFrameNanos = now;
        }
        float dt = Math.min(0.1F, (now - this.lastFrameNanos) / 1_000_000_000F);
        this.lastFrameNanos = now;

        boolean still = this.minecraft.options.panoramaSpeed().get() <= 0.0;
        float targetX = 0F;
        float targetY = 0F;
        float drift = 0F;
        float driftV = 0F;
        if (!still) {
            float halfW = Math.max(1F, this.width / 2F);
            float halfH = Math.max(1F, this.height / 2F);
            targetX = clampSigned((mouseX - halfW) / halfW);
            targetY = clampSigned((mouseY - halfH) / halfH);
            double phase = 2.0 * Math.PI * ((now - this.motionStartNanos) / 1_000_000_000.0) / DRIFT_LOOP_SECONDS;
            drift = (float) Math.sin(phase) * 0.8F;
            driftV = (float) Math.cos(phase) * 0.35F;
        }

        float ease = 1F - (float) Math.exp(-dt * PARALLAX_EASE_PER_SECOND);
        this.parallaxX += (targetX - this.parallaxX) * ease;
        this.parallaxY += (targetY - this.parallaxY) * ease;
        this.driftX = clampSigned(drift + this.parallaxX * PARALLAX_STRENGTH);
        this.driftY = clampSigned(driftV + this.parallaxY * PARALLAX_STRENGTH);
    }

    private static float clampSigned(float v) {
        return Math.max(-1F, Math.min(1F, v));
    }

    private static float clampUnit(float v) {
        return Math.max(0F, Math.min(1F, v));
    }
}
