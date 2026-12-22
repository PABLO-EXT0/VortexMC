package space.vortexmc.client.config;

/** Placement and visibility of one HUD element. Field values are always kept inside their valid ranges. */
public final class HudElementSettings {
    public static final float MIN_SCALE = 0.25F;
    public static final float MAX_SCALE = 4.0F;
    public static final int MAX_OFFSET = 4096;

    public boolean enabled = true;
    public HorizontalAnchor anchorX = HorizontalAnchor.LEFT;
    public VerticalAnchor anchorY = VerticalAnchor.TOP;
    public int offsetX = 0;
    public int offsetY = 0;
    public float scale = 1.0F;

    public HudElementSettings() {
    }

    public HudElementSettings(boolean enabled, HorizontalAnchor anchorX, VerticalAnchor anchorY, int offsetX, int offsetY, float scale) {
        this.enabled = enabled;
        this.anchorX = anchorX;
        this.anchorY = anchorY;
        this.offsetX = offsetX;
        this.offsetY = offsetY;
        this.scale = scale;
    }

    public HudElementSettings copy() {
        return new HudElementSettings(enabled, anchorX, anchorY, offsetX, offsetY, scale);
    }

    /** Replaces nulls and out-of-range values with safe ones. Returns this. */
    public HudElementSettings sanitize() {
        if (anchorX == null) {
            anchorX = HorizontalAnchor.LEFT;
        }
        if (anchorY == null) {
            anchorY = VerticalAnchor.TOP;
        }
        offsetX = clampOffset(offsetX);
        offsetY = clampOffset(offsetY);
        if (!Float.isFinite(scale) || scale <= 0.0F) {
            scale = 1.0F;
        }
        scale = Math.max(MIN_SCALE, Math.min(MAX_SCALE, scale));
        return this;
    }

    private static int clampOffset(int value) {
        return Math.max(-MAX_OFFSET, Math.min(MAX_OFFSET, value));
    }

    @Override
    public boolean equals(Object o) {
        if (this == o) {
            return true;
        }
        if (!(o instanceof HudElementSettings other)) {
            return false;
        }
        return enabled == other.enabled
            && anchorX == other.anchorX
            && anchorY == other.anchorY
            && offsetX == other.offsetX
            && offsetY == other.offsetY
            && Float.compare(scale, other.scale) == 0;
    }

    @Override
    public int hashCode() {
        return java.util.Objects.hash(enabled, anchorX, anchorY, offsetX, offsetY, scale);
    }

    @Override
    public String toString() {
        return "HudElementSettings[enabled=" + enabled + ", anchorX=" + anchorX + ", anchorY=" + anchorY
            + ", offsetX=" + offsetX + ", offsetY=" + offsetY + ", scale=" + scale + "]";
    }
}
