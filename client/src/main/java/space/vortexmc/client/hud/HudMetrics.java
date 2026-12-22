package space.vortexmc.client.hud;

/** Pixel metrics of the HUD parts at scale 1, in GUI pixels. Plain numbers, no game classes. */
public final class HudMetrics {
    /** Height of one line of the ui font. */
    public static final int LINE_HEIGHT = 9;
    public static final int PAD_X = 6;
    public static final int PAD_Y = 3;
    /** Height of a one-line text panel. */
    public static final int PANEL_HEIGHT = LINE_HEIGHT + PAD_Y * 2;
    /** Space between the panel and the screen edge by default, and between stacked default panels. */
    public static final int MARGIN = 4;
    /** Space between the number and its unit, such as "144" and "FPS". */
    public static final int UNIT_GAP = 3;

    public static final int KEYCAP = 18;
    public static final int WIDE_KEYCAP = 28;
    public static final int KEY_GAP = 2;
    public static final int KEYS_PAD = 4;
    /** Keystroke panel: three columns of keycaps wide, four rows tall. */
    public static final int KEYS_WIDTH = KEYCAP * 3 + KEY_GAP * 2 + KEYS_PAD * 2;
    public static final int KEYS_HEIGHT = KEYCAP * 4 + KEY_GAP * 3 + KEYS_PAD * 2;

    /** Distance in GUI pixels within which a dragged edge snaps to a target. */
    public static final int SNAP_PX = 4;
    /** Distance from the screen edge that a snapped edge is held at. */
    public static final int EDGE_MARGIN_PX = 4;

    /** Scale limits the editor allows with the mouse wheel. */
    public static final float EDIT_MIN_SCALE = 0.5F;
    public static final float EDIT_MAX_SCALE = 2.0F;

    /** Default top-left offset of the coordinates panel, directly under the FPS panel. */
    public static final int COORDINATES_DEFAULT_Y = MARGIN + PANEL_HEIGHT + MARGIN;

    /** Sample values shown when there is no world. */
    public static final int SAMPLE_FPS = 144;
    public static final int SAMPLE_X = 128;
    public static final int SAMPLE_Y = 64;
    public static final int SAMPLE_Z = -36;
    public static final float SAMPLE_YAW = -135F;

    private HudMetrics() {
    }
}
