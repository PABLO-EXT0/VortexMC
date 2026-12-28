package space.vortexmc.android;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.MotionEvent;
import android.view.View;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** Horizon-matched MCPE/Bedrock multi-touch controls. Coordinates sent to Sink are GLFW input codes. */
public final class TouchControls extends View {
    public interface Sink { void input(int type, double x, double y, int action); }
    public enum Preset { BEDROCK_CLASSIC, BEDROCK_NEW, D_PAD, JOYSTICK }
    private enum Id {
        UP, DOWN, LEFT, RIGHT, JUMP, SNEAK, SPRINT, ATTACK, PLACE,
        PAUSE, CHAT, INVENTORY, PERSPECTIVE, HOTBAR
    }

    private static final int KEY = 2, MOUSE = 1;
    private static final int KEY_SNEAK = 340, KEY_SPRINT = 341, KEY_PERSPECTIVE = 294;
    private static final int[] HOTBAR_KEYS = {49, 50, 51, 52, 53, 54, 55, 56, 57};

    private final Sink sink;
    private final SharedPreferences prefs;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path iconPath = new Path();
    private final RectF rect = new RectF();
    private final Map<Id, float[]> positions = new EnumMap<>(Id.class);
    private final Map<Integer, Id> pointers = new HashMap<>();
    private final Map<Integer, Integer> pointerCodes = new HashMap<>();
    private final Map<Integer, Integer> held = new HashMap<>();
    private final Map<Integer, Integer> heldTypes = new HashMap<>();
    private final Map<Integer, Float> pointerX = new HashMap<>(), pointerY = new HashMap<>();
    private final Map<Integer, float[]> lookPointers = new HashMap<>();
    private final Map<Integer, List<Integer>> joystickKeys = new HashMap<>();

    private Preset preset;
    private float scale = 1.0f;
    private int opacity = 80;
    private boolean editor;
    private boolean sneakToggled;
    private boolean sprintToggled;
    private int selectedSlot;
    private float safeLeft, safeTop, safeRight, safeBottom, density, baseSize, size;
    private Id dragging;
    private int activeJoystickPointer = -1;
    private float joystickAnchorX = Float.NaN, joystickAnchorY = Float.NaN;

    public TouchControls(Context context, Sink sink) {
        super(context);
        if (sink == null) throw new IllegalArgumentException("Sink is required");
        this.sink = sink;
        density = getResources().getDisplayMetrics().density;
        baseSize = 27 * density;
        prefs = context.getSharedPreferences("game-controls", Context.MODE_PRIVATE);
        int savedPreset = prefs.getInt("touch.preset", Preset.BEDROCK_NEW.ordinal());
        preset = Preset.values()[Math.max(0, Math.min(Preset.values().length - 1, savedPreset))];
        scale = clamp(prefs.getFloat("touch.scale", 1.0f), 0.6f, 1.5f);
        opacity = Math.max(0, Math.min(100, prefs.getInt("touch.opacity", 80)));
        size = baseSize * scale;
        loadPositions();
        setClickable(false);
        setFocusable(false);
        setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    public void setVisible(boolean visible) {
        if (!visible) releaseAll();
        setVisibility(visible ? VISIBLE : GONE);
    }

    public void setEditorEnabled(boolean enabled) {
        if (editor == enabled) return;
        if (!enabled) releaseAll();
        editor = enabled;
        dragging = null;
        invalidate();
    }

    public boolean isEditorEnabled() { return editor; }
    public Preset getPreset() { return preset; }
    public float getScale() { return scale; }
    public int getOpacity() { return opacity; }

    public void setPreset(Preset value) {
        if (value == null) throw new IllegalArgumentException("Preset is required");
        if (preset == value) return;
        releaseAll();
        preset = value;
        prefs.edit().putInt("touch.preset", value.ordinal()).apply();
        loadPositions();
        invalidate();
    }

    public void setScale(float value) {
        float clamped = clamp(value, 0.6f, 1.5f);
        if (Math.abs(scale - clamped) < 0.001f) return;
        scale = clamped;
        size = baseSize * scale;
        prefs.edit().putFloat("touch.scale", scale).apply();
        invalidate();
    }

    public void setOpacity(int percent) {
        int clamped = Math.max(0, Math.min(100, percent));
        if (opacity == clamped) return;
        opacity = clamped;
        prefs.edit().putInt("touch.opacity", opacity).apply();
        invalidate();
    }

    public void resetPositions() {
        releaseAll();
        SharedPreferences.Editor ed = prefs.edit();
        String prefix = "touch.pos." + preset.name().toLowerCase(Locale.ROOT) + ".";
        for (Id id : Id.values()) {
            ed.remove(prefix + id.name().toLowerCase(Locale.ROOT));
            ed.remove("touch.pos." + id.name().toLowerCase(Locale.ROOT));
        }
        ed.apply();
        loadPositions();
        invalidate();
    }

    /** Insets are pixels from the full view bounds and keep controls clear of cutouts/system gestures. */
    public void setSafeInsets(float left, float top, float right, float bottom) {
        safeLeft = Math.max(0, left); safeTop = Math.max(0, top);
        safeRight = Math.max(0, right); safeBottom = Math.max(0, bottom);
        invalidate();
    }

    /** Release every key/button still held; call when the game loses focus or pauses. */
    public void releaseAll() {
        sneakToggled = false;
        sprintToggled = false;
        activeJoystickPointer = -1;
        joystickAnchorX = Float.NaN;
        joystickAnchorY = Float.NaN;
        for (Integer code : new ArrayList<>(held.keySet())) {
            sink.input(heldTypes.getOrDefault(code, KEY), code, 0, 0);
        }
        held.clear(); heldTypes.clear(); pointers.clear(); pointerCodes.clear();
        pointerX.clear(); pointerY.clear(); joystickKeys.clear(); lookPointers.clear();
        dragging = null;
        invalidate();
    }

    @Override public void onWindowFocusChanged(boolean hasWindowFocus) {
        super.onWindowFocusChanged(hasWindowFocus);
        if (!hasWindowFocus) releaseAll();
    }

    private static float[] defaultPos(Preset p, Id id) {
        if (p == Preset.BEDROCK_CLASSIC || p == Preset.D_PAD) {
            switch (id) {
                case UP: return new float[]{.135f, .57f};
                case DOWN: return new float[]{.135f, .85f};
                case LEFT: return new float[]{.070f, .71f};
                case RIGHT: return new float[]{.200f, .71f};
                case SNEAK: return p == Preset.BEDROCK_CLASSIC
                        ? new float[]{.135f, .71f}
                        : new float[]{.81f, .86f};
                case SPRINT: return new float[]{.735f, .78f};
                case JUMP: return new float[]{.92f, .78f};
                case ATTACK: return new float[]{.84f, .68f};
                case PLACE: return new float[]{.92f, .57f};
                case PAUSE: return new float[]{.56f, .05f};
                case CHAT: return new float[]{.50f, .05f};
                case PERSPECTIVE: return new float[]{.44f, .05f};
                case INVENTORY: return new float[]{.735f, .94f};
                case HOTBAR: return new float[]{.50f, .93f};
            }
        }
        // BEDROCK_NEW (Horizon Default) / JOYSTICK (Fixed)
        switch (id) {
            case UP: return new float[]{.13f, .58f};
            case DOWN: return new float[]{.13f, .85f};
            case LEFT: return new float[]{.11f, .77f};
            case RIGHT: return new float[]{.20f, .72f};
            case PLACE: return new float[]{.92f, .57f};
            case JUMP: return new float[]{.92f, .78f};
            case ATTACK: return new float[]{.84f, .68f};
            case SPRINT: return new float[]{.735f, .78f};
            case SNEAK: return new float[]{.81f, .86f};
            case INVENTORY: return new float[]{.735f, .94f};
            case PERSPECTIVE: return new float[]{.44f, .05f};
            case CHAT: return new float[]{.50f, .05f};
            case PAUSE: return new float[]{.56f, .05f};
            case HOTBAR: return new float[]{.50f, .93f};
            default: return new float[]{.5f, .5f};
        }
    }

    private void loadPositions() {
        String prefix = "touch.pos." + preset.name().toLowerCase(Locale.ROOT) + ".";
        for (Id id : Id.values()) {
            String saved = prefs.getString(prefix + id.name().toLowerCase(Locale.ROOT), null);
            float[] def = defaultPos(preset, id);
            float x = def[0], y = def[1];
            if (saved != null) {
                try {
                    String[] parts = saved.split(",");
                    x = Float.parseFloat(parts[0]);
                    y = Float.parseFloat(parts[1]);
                } catch (RuntimeException ignored) {
                    x = def[0];
                    y = def[1];
                }
            }
            positions.put(id, new float[]{clamp(x, .03f, .97f), clamp(y, .03f, .97f)});
        }
    }

    private boolean isJoystickMode() { return preset == Preset.BEDROCK_NEW || preset == Preset.JOYSTICK; }
    private boolean isDynamicJoystick() { return preset == Preset.BEDROCK_NEW; }
    private boolean isMcpeStyle() { return preset == Preset.BEDROCK_CLASSIC || preset == Preset.BEDROCK_NEW; }
    private boolean isToggleSneak() { return isMcpeStyle(); }

    private float left() { return safeLeft + size + 8 * density; }
    private float top() { return safeTop + size * 0.72f + 4 * density; }
    private float right() { return Math.max(left(), getWidth() - safeRight - size - 8 * density); }
    private float bottom() { return Math.max(top(), getHeight() - safeBottom - size * 0.72f - 4 * density); }
    private float cx(Id id) { return left() + positions.get(id)[0] * (right() - left()); }
    private float cy(Id id) { return top() + positions.get(id)[1] * (bottom() - top()); }

    private float radius(Id id) {
        switch (id) {
            case JUMP:
            case PLACE:
            case ATTACK: return size * 1.00f;
            case SNEAK:
            case SPRINT: return size * 0.80f;
            case INVENTORY: return size * 0.68f;
            case PAUSE:
            case CHAT:
            case PERSPECTIVE: return size * 0.56f;
            case HOTBAR: return size * 0.66f;
            default: return size * 0.90f;
        }
    }

    private int withAlpha(int argb, float factor) {
        int base = (argb >>> 24) & 0xff;
        int alpha = Math.max(0, Math.min(255, Math.round(base * (opacity / 100f) * factor)));
        return (argb & 0x00ffffff) | (alpha << 24);
    }

    @Override protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (getVisibility() != VISIBLE) return;
        if ((opacity == 0 || (GameSettings.isGamepadAutoHide(getContext()) && GameSettings.hasGamepad())) && !editor) return;

        if (isJoystickMode()) {
            drawJoystick(canvas);
        } else {
            drawMovePad(canvas, Id.UP);
            drawMovePad(canvas, Id.DOWN);
            drawMovePad(canvas, Id.LEFT);
            drawMovePad(canvas, Id.RIGHT);
        }

        drawActionButton(canvas, Id.JUMP);
        drawActionButton(canvas, Id.SNEAK);
        drawActionButton(canvas, Id.SPRINT);
        drawActionButton(canvas, Id.ATTACK);
        drawActionButton(canvas, Id.PLACE);
        drawActionButton(canvas, Id.INVENTORY);
        drawTopButton(canvas, Id.PERSPECTIVE);
        drawTopButton(canvas, Id.CHAT);
        drawTopButton(canvas, Id.PAUSE);
        if (editor) {
            drawHotbarGuide(canvas);
        }

        if (editor) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(0xee17212b);
            rect.set(getWidth() / 2f - 148 * density, safeTop + 6 * density,
                    getWidth() / 2f + 148 * density, safeTop + 36 * density);
            canvas.drawRoundRect(rect, 14 * density, 14 * density, paint);
            paint.setColor(0xffffffff);
            paint.setTextAlign(Paint.Align.CENTER);
            paint.setTextSize(11.5f * density);
            canvas.drawText("DRAG BUTTONS  ·  TAP TOP-RIGHT CHIP WHEN DONE",
                    getWidth() / 2f, safeTop + 25 * density, paint);
        }
    }

    private boolean isButtonPressed(Id id) {
        if (id == Id.SNEAK && isToggleSneak() && sneakToggled) return true;
        if (id == Id.SPRINT && sprintToggled) return true;
        return pointers.containsValue(id);
    }

    private void drawMovePad(Canvas c, Id id) {
        float x = cx(id), y = cy(id), r = radius(id);
        boolean pressed = isButtonPressed(id);
        if (isMcpeStyle()) {
            drawHorizonTile(c, x, y, r * 0.94f, r * 0.94f, 4 * density, pressed);
        } else {
            drawCircleControl(c, x, y, r, pressed);
        }
        drawIcon(c, id, x, y, r * 0.50f, pressed);
    }

    private void drawActionButton(Canvas c, Id id) {
        float x = cx(id), y = cy(id), r = radius(id);
        boolean pressed = isButtonPressed(id);
        if (isMcpeStyle()) {
            float half = id == Id.INVENTORY ? r * 0.92f : r * 0.95f;
            drawHorizonTile(c, x, y, half, half, 4 * density, pressed);
        } else {
            drawCircleControl(c, x, y, r, pressed);
        }
        drawIcon(c, id, x, y, r * 0.52f, pressed);
    }

    private void drawTopButton(Canvas c, Id id) {
        float x = cx(id), y = cy(id);
        float half = size * 0.56f;
        boolean pressed = isButtonPressed(id);
        drawHorizonTile(c, x, y, half, half, 3.5f * density, pressed);
        drawIcon(c, id, x, y, half * 0.62f, pressed);
    }

    /** Exact Horizon MCPE translucent light-slate tile with inner top-left highlight and dark outer border. */
    private void drawHorizonTile(Canvas c, float x, float y, float hw, float hh, float corner, boolean pressed) {
        float bw = Math.max(1.4f * density, Math.min(hw, hh) * 0.08f);
        rect.set(x - hw, y - hh, x + hw, y + hh);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(editor ? 0x9936d5bd : (pressed ? 0xb8d8dde6 : 0x8ca8aeb8), 1f));
        c.drawRoundRect(rect, corner, corner, paint);

        // Top & left crisp light inner bevel highlight
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(bw);
        paint.setColor(withAlpha(pressed ? 0xffffffff : 0x99ffffff, 1f));
        c.drawLine(rect.left + bw, rect.top + bw * 0.6f, rect.right - bw, rect.top + bw * 0.6f, paint);
        c.drawLine(rect.left + bw * 0.6f, rect.top + bw, rect.left + bw * 0.6f, rect.bottom - bw, paint);

        // Crisp dark charcoal outer border matching Horizon
        paint.setStrokeWidth(1.5f * density);
        paint.setColor(withAlpha(editor ? 0xffa7fff1 : 0xc81a1c20, 1f));
        c.drawRoundRect(rect, corner, corner, paint);
    }

    /** Classic circular control option for non-Horizon presets. */
    private void drawCircleControl(Canvas c, float x, float y, float r, boolean pressed) {
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(editor ? 0xaa36d5bd : (pressed ? 0x98d8dde6 : 0x7a18181c), 1f));
        c.drawCircle(x, y, r, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(pressed ? 2.0f * density : 1.5f * density);
        paint.setColor(withAlpha(editor ? 0xffa7fff1 : (pressed ? 0xffffffff : 0x8ce8ecf2), 1f));
        c.drawCircle(x, y, r, paint);
    }

    /** Drawn only inside the layout editor so Minecraft's real hotbar stays completely unobstructed during play. */
    private void drawHotbarGuide(Canvas c) {
        float slotW = size * 1.18f;
        float slotH = size * 1.12f;
        float totalW = slotW * 9f;
        float leftX = cx(Id.HOTBAR) - totalW / 2f;
        float topY = cy(Id.HOTBAR) - slotH / 2f;
        float corner = 5 * density;

        rect.set(leftX, topY, leftX + totalW, topY + slotH);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(0x7a18181c, 1f));
        c.drawRoundRect(rect, corner, corner, paint);

        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.5f * density);
        paint.setColor(withAlpha(0xffa7fff1, 1f));
        c.drawRoundRect(rect, corner, corner, paint);

        paint.setStyle(Paint.Style.FILL);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setTextSize(10.5f * density);
        paint.setColor(withAlpha(0xffffffff, 1f));
        c.drawText("HOTBAR TAP ZONE", cx(Id.HOTBAR), topY + slotH / 2f + 3.5f * density, paint);
    }

    private float joystickBaseX() {
        return !Float.isNaN(joystickAnchorX) ? joystickAnchorX : cx(Id.LEFT);
    }

    private float joystickBaseY() {
        return !Float.isNaN(joystickAnchorY) ? joystickAnchorY : cy(Id.LEFT);
    }

    /** Horizon rounded-square MCPE joystick frame + inner rounded-square thumb knob. */
    private void drawJoystick(Canvas c) {
        float x = joystickBaseX(), y = joystickBaseY(), half = size * 1.80f;
        float corner = 8 * density;
        boolean active = activeJoystickPointer != -1;

        if (preset == Preset.JOYSTICK) {
            drawCircleControl(c, x, y, half, active);
        } else {
            rect.set(x - half, y - half, x + half, y + half);
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(withAlpha(editor ? 0x6636d5bd : 0x44a8aeb8, 1f));
            c.drawRoundRect(rect, corner, corner, paint);

            // Subtle inner light edge + crisp dark outer frame matching Horizon
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(1.4f * density);
            paint.setColor(withAlpha(0x88ffffff, 1f));
            rect.set(x - half + 1.5f * density, y - half + 1.5f * density,
                    x + half - 1.5f * density, y + half - 1.5f * density);
            c.drawRoundRect(rect, corner * 0.8f, corner * 0.8f, paint);

            rect.set(x - half, y - half, x + half, y + half);
            paint.setStrokeWidth(1.6f * density);
            paint.setColor(withAlpha(editor ? 0xffa7fff1 : 0xc81a1c20, 1f));
            c.drawRoundRect(rect, corner, corner, paint);
        }

        float kx = x, ky = y;
        boolean autoSprint = false;
        if (active) {
            Float px = pointerX.get(activeJoystickPointer), py = pointerY.get(activeJoystickPointer);
            if (px != null && py != null) {
                float lim = half * 0.66f;
                float dx = px - x, dy = py - y;
                if (preset == Preset.JOYSTICK) {
                    float dist = (float) Math.hypot(dx, dy);
                    if (dist > lim) { dx *= lim / dist; dy *= lim / dist; }
                } else {
                    dx = clamp(dx, -lim, lim);
                    dy = clamp(dy, -lim, lim);
                }
                kx += dx; ky += dy;
                autoSprint = isDynamicJoystick() && dy < -half * 0.48f;
            }
        }

        float kh = size * 0.66f;
        float kCorner = 5 * density;
        if (preset == Preset.JOYSTICK) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(withAlpha(editor ? 0xd936d5bd : 0xd0ffffff, 1f));
            c.drawCircle(kx, ky, kh, paint);
        } else {
            rect.set(kx - kh, ky - kh, kx + kh, ky + kh);
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(withAlpha(editor ? 0xd936d5bd : (active || autoSprint ? 0xc8d8dde6 : 0x9ea8aeb8), 1f));
            c.drawRoundRect(rect, kCorner, kCorner, paint);

            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(1.3f * density);
            paint.setColor(withAlpha(0x99ffffff, 1f));
            c.drawLine(rect.left + 2 * density, rect.top + 1.2f * density, rect.right - 2 * density, rect.top + 1.2f * density, paint);
            c.drawLine(rect.left + 1.2f * density, rect.top + 2 * density, rect.left + 1.2f * density, rect.bottom - 2 * density, paint);

            paint.setStrokeWidth(1.6f * density);
            paint.setColor(withAlpha(0xc81a1c20, 1f));
            c.drawRoundRect(rect, kCorner, kCorner, paint);
        }
    }

    private void drawIcon(Canvas c, Id id, float x, float y, float s, boolean pressed) {
        int iconColor = isMcpeStyle()
                ? withAlpha(pressed ? 0xff0d0f12 : 0xee1a1c20, 1f)
                : withAlpha(pressed ? 0xffffffff : 0xfff2f2f6, 1f);
        paint.setColor(iconColor);
        paint.setStrokeCap(Paint.Cap.SQUARE);
        paint.setStrokeJoin(Paint.Join.MITER);
        iconPath.reset();
        switch (id) {
            case UP:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x, y - s * 0.62f);
                iconPath.lineTo(x - s * 0.66f, y + s * 0.48f);
                iconPath.lineTo(x + s * 0.66f, y + s * 0.48f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case DOWN:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x, y + s * 0.62f);
                iconPath.lineTo(x - s * 0.66f, y - s * 0.48f);
                iconPath.lineTo(x + s * 0.66f, y - s * 0.48f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case LEFT:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x - s * 0.62f, y);
                iconPath.lineTo(x + s * 0.48f, y - s * 0.66f);
                iconPath.lineTo(x + s * 0.48f, y + s * 0.66f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case RIGHT:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x + s * 0.62f, y);
                iconPath.lineTo(x - s * 0.48f, y - s * 0.66f);
                iconPath.lineTo(x - s * 0.48f, y + s * 0.66f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case JUMP:
                // Horizon style: crisp up-arrow above ground bar
                paint.setStyle(Paint.Style.FILL);
                float jw = s * 0.24f;
                iconPath.moveTo(x, y - s * 0.66f);
                iconPath.lineTo(x + s * 0.56f, y - s * 0.10f);
                iconPath.lineTo(x + jw, y - s * 0.10f);
                iconPath.lineTo(x + jw, y + s * 0.28f);
                iconPath.lineTo(x - jw, y + s * 0.28f);
                iconPath.lineTo(x - jw, y - s * 0.10f);
                iconPath.lineTo(x - s * 0.56f, y - s * 0.10f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                c.drawRect(x - s * 0.64f, y + s * 0.44f, x + s * 0.64f, y + s * 0.64f, paint);
                break;
            case SNEAK:
                // Horizon style: crisp down-arrow over ground bar
                paint.setStyle(Paint.Style.FILL);
                float sw = s * 0.24f;
                iconPath.moveTo(x - sw, y - s * 0.58f);
                iconPath.lineTo(x + sw, y - s * 0.58f);
                iconPath.lineTo(x + sw, y - s * 0.10f);
                iconPath.lineTo(x + s * 0.54f, y - s * 0.10f);
                iconPath.lineTo(x, y + s * 0.42f);
                iconPath.lineTo(x - s * 0.54f, y - s * 0.10f);
                iconPath.lineTo(x - sw, y - s * 0.10f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                c.drawRect(x - s * 0.62f, y + s * 0.50f, x + s * 0.62f, y + s * 0.68f, paint);
                break;
            case SPRINT:
                // Bold Horizon >> chevrons
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(Math.max(2.4f * density, s * 0.24f));
                iconPath.moveTo(x - s * 0.58f, y - s * 0.46f);
                iconPath.lineTo(x - s * 0.08f, y);
                iconPath.lineTo(x - s * 0.58f, y + s * 0.46f);
                iconPath.moveTo(x + s * 0.08f, y - s * 0.46f);
                iconPath.lineTo(x + s * 0.58f, y);
                iconPath.lineTo(x + s * 0.08f, y + s * 0.46f);
                c.drawPath(iconPath, paint);
                break;
            case ATTACK:
                // Bold pixel-stepped sword matching Horizon attack icon
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(Math.max(2.6f * density, s * 0.26f));
                c.drawLine(x - s * 0.52f, y + s * 0.52f, x + s * 0.52f, y - s * 0.52f, paint);
                c.drawLine(x - s * 0.52f, y + s * 0.06f, x - s * 0.06f, y + s * 0.52f, paint);
                break;
            case PLACE:
                // Split crosshair 4 bars with center gap (exact Horizon Use/Place icon)
                paint.setStyle(Paint.Style.FILL);
                float t = Math.max(1.8f * density, s * 0.16f);
                float gap = s * 0.22f;
                c.drawRect(x - s * 0.68f, y - t, x - gap, y + t, paint);
                c.drawRect(x + gap, y - t, x + s * 0.68f, y + t, paint);
                c.drawRect(x - t, y - s * 0.68f, x + t, y - gap, paint);
                c.drawRect(x - t, y + gap, x + t, y + s * 0.68f, paint);
                break;
            case PAUSE:
                paint.setStyle(Paint.Style.FILL);
                c.drawRect(x - s * 0.44f, y - s * 0.54f, x - s * 0.14f, y + s * 0.54f, paint);
                c.drawRect(x + s * 0.14f, y - s * 0.54f, x + s * 0.44f, y + s * 0.54f, paint);
                break;
            case CHAT:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(1.9f * density);
                iconPath.moveTo(x - s * 0.62f, y - s * 0.44f);
                iconPath.lineTo(x + s * 0.62f, y - s * 0.44f);
                iconPath.lineTo(x + s * 0.62f, y + s * 0.30f);
                iconPath.lineTo(x - s * 0.12f, y + s * 0.30f);
                iconPath.lineTo(x - s * 0.48f, y + s * 0.62f);
                iconPath.lineTo(x - s * 0.38f, y + s * 0.30f);
                iconPath.lineTo(x - s * 0.62f, y + s * 0.30f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case INVENTORY:
                paint.setStyle(Paint.Style.FILL);
                float dotHalf = Math.max(1.7f * density, s * 0.15f);
                c.drawRect(x - s * 0.56f - dotHalf, y - dotHalf, x - s * 0.56f + dotHalf, y + dotHalf, paint);
                c.drawRect(x - dotHalf, y - dotHalf, x + dotHalf, y + dotHalf, paint);
                c.drawRect(x + s * 0.56f - dotHalf, y - dotHalf, x + s * 0.56f + dotHalf, y + dotHalf, paint);
                break;
            case PERSPECTIVE:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(1.8f * density);
                rect.set(x - s * 0.56f, y - s * 0.34f, x + s * 0.56f, y + s * 0.46f);
                c.drawRoundRect(rect, 2 * density, 2 * density, paint);
                c.drawCircle(x, y + s * 0.06f, s * 0.22f, paint);
                c.drawLine(x - s * 0.22f, y - s * 0.52f, x + s * 0.22f, y - s * 0.52f, paint);
                break;
            default:
                break;
        }
    }

    @Override public boolean onTouchEvent(MotionEvent e) {
        int action = e.getActionMasked(), index = e.getActionIndex(), id = e.getPointerId(index);
        if (editor) {
            if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
                dragging = nearest(e.getX(index), e.getY(index));
                return dragging != null;
            }
            if (action == MotionEvent.ACTION_MOVE && dragging != null) {
                float[] p = positions.get(dragging);
                p[0] = clamp((e.getX() - left()) / Math.max(1, right() - left()), .02f, .98f);
                p[1] = clamp((e.getY() - top()) / Math.max(1, bottom() - top()), .02f, .98f);
                invalidate();
                return true;
            }
            if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP || action == MotionEvent.ACTION_CANCEL) {
                if (dragging != null) savePosition(dragging);
                dragging = null;
                return true;
            }
            return dragging != null;
        }

        if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
            float x = e.getX(index), y = e.getY(index);
            Id hit = nearest(x, y);
            // In dynamic Horizon Joystick mode, touching anywhere in the lower-left strip spawns the joystick smoothly.
            if (hit == null && isDynamicJoystick() && activeJoystickPointer == -1
                    && x < getWidth() * 0.42f && y > getHeight() * 0.34f) {
                hit = Id.LEFT;
            }
            if (hit == null) {
                if (action == MotionEvent.ACTION_POINTER_DOWN && !pointers.isEmpty()) {
                    lookPointers.put(id, new float[]{x, y});
                    return true;
                }
                return false;
            }
            pointers.put(id, hit);
            pointerX.put(id, x);
            pointerY.put(id, y);
            if (hit == Id.HOTBAR) {
                float slotW = size * 1.18f;
                int slot = Math.max(0, Math.min(8, Math.round((x - cx(Id.HOTBAR)) / slotW + 4f)));
                selectedSlot = slot;
                pointerCodes.put(id, HOTBAR_KEYS[slot]);
                pressCode(KEY, HOTBAR_KEYS[slot]);
            } else if (hit == Id.SNEAK && isToggleSneak()) {
                sneakToggled = !sneakToggled;
                if (sneakToggled) pressCode(KEY, KEY_SNEAK);
                else releaseCode(KEY, KEY_SNEAK);
            } else if (hit == Id.SPRINT) {
                sprintToggled = !sprintToggled;
                if (sprintToggled) pressCode(KEY, KEY_SPRINT);
                else releaseCode(KEY, KEY_SPRINT);
            } else if (isJoystickMode() && hit == Id.LEFT) {
                activeJoystickPointer = id;
                if (isDynamicJoystick()) {
                    joystickAnchorX = x;
                    joystickAnchorY = y;
                } else {
                    joystickAnchorX = cx(Id.LEFT);
                    joystickAnchorY = cy(Id.LEFT);
                }
                updateJoystick(id, x, y);
            } else {
                press(hit);
            }
            invalidate();
            return true;
        }

        if (action == MotionEvent.ACTION_MOVE) {
            for (int i = 0; i < e.getPointerCount(); i++) {
                int pid = e.getPointerId(i);
                Id hit = pointers.get(pid);
                if (hit != null) {
                    pointerX.put(pid, e.getX(i));
                    pointerY.put(pid, e.getY(i));
                    if (isJoystickMode() && hit == Id.LEFT) updateJoystick(pid, e.getX(i), e.getY(i));
                } else if (lookPointers.containsKey(pid)) {
                    float[] old = lookPointers.get(pid);
                    float nx = e.getX(i), ny = e.getY(i);
                    sink.input(0, nx - old[0], ny - old[1], 2);
                    old[0] = nx; old[1] = ny;
                }
            }
            invalidate();
            return !pointers.isEmpty() || !lookPointers.isEmpty();
        }

        if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP) {
            Id hit = pointers.remove(id);
            pointerX.remove(id);
            pointerY.remove(id);
            if (hit == null && lookPointers.remove(id) != null) return true;
            if (hit != null) {
                Integer selected = pointerCodes.remove(id);
                if (selected != null) releaseCode(KEY, selected);
                else if (hit == Id.SNEAK && isToggleSneak()) { /* toggle state stays until tapped again */ }
                else if (hit == Id.SPRINT) { /* sprint toggle stays until tapped again */ }
                else if (isJoystickMode() && hit == Id.LEFT) clearJoystick(id);
                else release(hit);
                invalidate();
                return true;
            }
        }

        if (action == MotionEvent.ACTION_CANCEL) {
            releaseAll();
            return true;
        }
        return false;
    }

    private Id nearest(float x, float y) {
        Id best = null;
        float distance = Float.MAX_VALUE;
        for (Id id : Id.values()) {
            if (id == Id.UP || id == Id.DOWN || id == Id.RIGHT) continue;
            if (id == Id.HOTBAR) {
                float slotW = size * 1.18f;
                float slotH = size * 1.12f;
                float halfW = slotW * 4.5f + 6 * density;
                float halfH = slotH * 0.65f + 6 * density;
                if (Math.abs(x - cx(id)) <= halfW && Math.abs(y - cy(id)) <= halfH) {
                    float d = (y - cy(id)) * (y - cy(id));
                    if (d < distance) { distance = d; best = id; }
                }
                continue;
            }
            float bx = cx(id), by = cy(id);
            float r = (id == Id.LEFT && isJoystickMode()) ? size * 2.0f : radius(id) * 1.24f;
            float d = (x - bx) * (x - bx) + (y - by) * (y - by);
            if (d < r * r && d < distance) { distance = d; best = id; }
        }
        if (!isJoystickMode()) {
            for (Id id : new Id[]{Id.UP, Id.DOWN, Id.LEFT, Id.RIGHT}) {
                float d = (x - cx(id)) * (x - cx(id)) + (y - cy(id)) * (y - cy(id));
                float r = radius(id) * 1.15f;
                if (d < r * r && d < distance) { distance = d; best = id; }
            }
        }
        return best;
    }

    private void press(Id id) { pressCode(type(id), code(id)); }
    private void pressCode(int type, int code) {
        if (code < 0) return;
        int count = held.getOrDefault(code, 0);
        held.put(code, count + 1);
        heldTypes.put(code, type);
        if (count == 0) sink.input(type, code, 0, 1);
    }

    private void release(Id id) { releaseCode(type(id), code(id)); }
    private void releaseCode(int type, int code) {
        if (code < 0) return;
        int count = held.getOrDefault(code, 0);
        if (count <= 1) {
            if (count == 1) sink.input(heldTypes.getOrDefault(code, type), code, 0, 0);
            held.remove(code);
            heldTypes.remove(code);
        } else {
            held.put(code, count - 1);
        }
    }

    private int type(Id id) { return id == Id.ATTACK || id == Id.PLACE ? MOUSE : KEY; }
    private int code(Id id) {
        switch (id) {
            case UP: return 87;
            case DOWN: return 83;
            case LEFT: return 65;
            case RIGHT: return 68;
            case JUMP: return 32;
            case SNEAK: return KEY_SNEAK;
            case SPRINT: return KEY_SPRINT;
            case INVENTORY: return 69;
            case ATTACK: return 0;
            case PLACE: return 1;
            case PAUSE: return 256;
            case CHAT: return 84;
            case PERSPECTIVE: return KEY_PERSPECTIVE;
            default: return -1;
        }
    }

    private void updateJoystick(int pointer, float x, float y) {
        float ax = joystickBaseX(), ay = joystickBaseY();
        float dx = x - ax, dy = y - ay, limit = size * 1.80f;
        dx = clamp(dx, -limit, limit);
        dy = clamp(dy, -limit, limit);
        setJoystickKey(pointer, 87, dy < -size * .32f);
        setJoystickKey(pointer, 83, dy > size * .32f);
        setJoystickKey(pointer, 65, dx < -size * .32f);
        setJoystickKey(pointer, 68, dx > size * .32f);
        setJoystickKey(pointer, KEY_SPRINT, isDynamicJoystick() && dy < -limit * 0.48f);
    }

    private void setJoystickKey(int pointer, int key, boolean down) {
        List<Integer> keys = joystickKeys.computeIfAbsent(pointer, k -> new ArrayList<>());
        boolean has = keys.contains(key);
        if (down && !has) {
            keys.add(key);
            int n = held.getOrDefault(key, 0);
            held.put(key, n + 1);
            heldTypes.put(key, KEY);
            if (n == 0) sink.input(KEY, key, 0, 1);
        } else if (!down && has) {
            keys.remove((Integer) key);
            int n = held.getOrDefault(key, 0);
            if (n <= 1) {
                held.remove(key);
                heldTypes.remove(key);
                sink.input(KEY, key, 0, 0);
            } else {
                held.put(key, n - 1);
            }
        }
    }

    private void clearJoystick(int pointer) {
        if (activeJoystickPointer == pointer) {
            activeJoystickPointer = -1;
            joystickAnchorX = Float.NaN;
            joystickAnchorY = Float.NaN;
        }
        List<Integer> pressed = joystickKeys.remove(pointer);
        if (pressed == null) return;
        for (int key : new ArrayList<>(pressed)) {
            int n = held.getOrDefault(key, 0);
            if (n <= 1) {
                held.remove(key);
                heldTypes.remove(key);
                sink.input(KEY, key, 0, 0);
            } else {
                held.put(key, n - 1);
            }
        }
    }

    private void savePosition(Id id) {
        float[] p = positions.get(id);
        prefs.edit().putString("touch.pos." + preset.name().toLowerCase(Locale.ROOT) + "."
                + id.name().toLowerCase(Locale.ROOT), p[0] + "," + p[1]).apply();
    }

    private static float clamp(float n, float low, float high) { return Math.max(low, Math.min(high, n)); }
}
