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

/** Configurable, multi-touch game controls. Coordinates sent to Sink are GLFW input codes. */
public final class TouchControls extends View {
    public interface Sink { void input(int type, double x, double y, int action); }
    public enum Preset { BEDROCK_CLASSIC, BEDROCK_NEW, D_PAD, JOYSTICK }
    private enum Id { UP, DOWN, LEFT, RIGHT, JUMP, SNEAK, INVENTORY, ATTACK, PLACE, PAUSE, CHAT, HOTBAR }

    private static final int KEY = 2, MOUSE = 1;
    private static final int KEY_SNEAK = 340, KEY_SPRINT = 341;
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
    private int selectedSlot;
    private float safeLeft, safeTop, safeRight, safeBottom, density, baseSize, size;
    private Id dragging;

    public TouchControls(Context context, Sink sink) {
        super(context);
        if (sink == null) throw new IllegalArgumentException("Sink is required");
        this.sink = sink;
        density = getResources().getDisplayMetrics().density;
        baseSize = 27 * density;
        prefs = context.getSharedPreferences("game-controls", Context.MODE_PRIVATE);
        int savedPreset = prefs.getInt("touch.preset", Preset.BEDROCK_CLASSIC.ordinal());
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
        for (Id id : Id.values()) {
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
        for (Integer code : new ArrayList<>(held.keySet()))
            sink.input(heldTypes.getOrDefault(code, KEY), code, 0, 0);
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
                case UP: return new float[]{.13f, .58f};
                case DOWN: return new float[]{.13f, .86f};
                case LEFT: return new float[]{.065f, .72f};
                case RIGHT: return new float[]{.195f, .72f};
                case SNEAK: return p == Preset.BEDROCK_CLASSIC
                        ? new float[]{.13f, .72f}
                        : new float[]{.76f, .80f};
                case JUMP: return new float[]{.89f, .75f};
                case ATTACK: return new float[]{.79f, .56f};
                case PLACE: return new float[]{.90f, .54f};
                case PAUSE: return new float[]{.44f, .07f};
                case CHAT: return new float[]{.50f, .07f};
                case INVENTORY: return new float[]{.56f, .07f};
                case HOTBAR: return new float[]{.50f, .92f};
            }
        }
        // BEDROCK_NEW / JOYSTICK
        switch (id) {
            case UP: return new float[]{.13f, .58f};
            case DOWN: return new float[]{.13f, .86f};
            case LEFT: return new float[]{.13f, .72f};
            case RIGHT: return new float[]{.195f, .72f};
            case SNEAK: return new float[]{.77f, .79f};
            case JUMP: return new float[]{.89f, .75f};
            case ATTACK: return new float[]{.79f, .56f};
            case PLACE: return new float[]{.90f, .54f};
            case PAUSE: return new float[]{.44f, .07f};
            case CHAT: return new float[]{.50f, .07f};
            case INVENTORY: return new float[]{.56f, .07f};
            case HOTBAR: return new float[]{.50f, .92f};
            default: return new float[]{.5f, .5f};
        }
    }

    private void loadPositions() {
        for (Id id : Id.values()) {
            String key = "touch.pos." + id.name().toLowerCase(Locale.ROOT);
            String saved = prefs.getString(key, null);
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
            positions.put(id, new float[]{clamp(x, .03f, .97f), clamp(y, .05f, .95f)});
        }
    }

    private boolean isJoystickMode() { return preset == Preset.BEDROCK_NEW || preset == Preset.JOYSTICK; }
    private boolean isBedrockStyle() { return preset == Preset.BEDROCK_CLASSIC || preset == Preset.BEDROCK_NEW; }
    private boolean isToggleSneak() { return isBedrockStyle(); }

    private float left() { return safeLeft + size + 8 * density; }
    private float top() { return safeTop + size + 8 * density; }
    private float right() { return Math.max(left(), getWidth() - safeRight - size - 8 * density); }
    private float bottom() { return Math.max(top(), getHeight() - safeBottom - size - 8 * density); }
    private float cx(Id id) { return left() + positions.get(id)[0] * (right() - left()); }
    private float cy(Id id) { return top() + positions.get(id)[1] * (bottom() - top()); }

    private float radius(Id id) {
        switch (id) {
            case JUMP: return size * 1.12f;
            case ATTACK:
            case PLACE: return size * 1.02f;
            case SNEAK: return isBedrockStyle() && !isJoystickMode() ? size * 0.86f : size * 0.90f;
            case PAUSE:
            case CHAT:
            case INVENTORY: return size * 0.68f;
            case HOTBAR: return size * 0.66f;
            default: return size * 0.95f;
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
        drawActionButton(canvas, Id.ATTACK);
        drawActionButton(canvas, Id.PLACE);
        drawTopButton(canvas, Id.PAUSE);
        drawTopButton(canvas, Id.CHAT);
        drawTopButton(canvas, Id.INVENTORY);
        drawHotbar(canvas);

        if (editor) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(0xee17212b);
            rect.set(getWidth() / 2f - 140 * density, safeTop + 6 * density,
                    getWidth() / 2f + 140 * density, safeTop + 36 * density);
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
        return pointers.containsValue(id);
    }

    private void drawMovePad(Canvas c, Id id) {
        float x = cx(id), y = cy(id), r = radius(id);
        boolean pressed = isButtonPressed(id);
        float alphaBoost = editor ? 1f : (pressed ? 1.25f : 1f);
        if (preset == Preset.BEDROCK_CLASSIC) {
            drawBevelTile(c, x, y, r * 0.96f, r * 0.96f, 8 * density, pressed, alphaBoost);
        } else {
            drawCircleControl(c, x, y, r, pressed, alphaBoost);
        }
        drawIcon(c, id, x, y, r * 0.52f);
    }

    private void drawActionButton(Canvas c, Id id) {
        float x = cx(id), y = cy(id), r = radius(id);
        boolean pressed = isButtonPressed(id);
        float alphaBoost = editor ? 1f : (pressed ? 1.25f : 1f);
        if (preset == Preset.BEDROCK_CLASSIC) {
            drawBevelTile(c, x, y, r * 0.96f, r * 0.96f, 12 * density, pressed, alphaBoost);
        } else {
            drawCircleControl(c, x, y, r, pressed, alphaBoost);
        }
        drawIcon(c, id, x, y, r * 0.54f);
    }

    private void drawTopButton(Canvas c, Id id) {
        float x = cx(id), y = cy(id);
        float halfW = size * 0.72f, halfH = size * 0.54f;
        boolean pressed = isButtonPressed(id);
        drawBevelTile(c, x, y, halfW, halfH, 8 * density, pressed, editor ? 1f : 1f);
        drawIcon(c, id, x, y, halfH * 0.62f);
    }

    private void drawBevelTile(Canvas c, float x, float y, float hw, float hh, float corner,
                               boolean pressed, float boost) {
        rect.set(x - hw, y - hh, x + hw, y + hh);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(editor ? 0xb836d5bd : (pressed ? 0xb836d5bd : 0xa0181c22), boost));
        c.drawRoundRect(rect, corner, corner, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.6f * density);
        paint.setColor(withAlpha(editor || pressed ? 0xffa7fff1 : 0x88ffffff, boost));
        c.drawRoundRect(rect, corner, corner, paint);
    }

    private void drawCircleControl(Canvas c, float x, float y, float r, boolean pressed, float boost) {
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(editor ? 0xb836d5bd : (pressed ? 0xb84ade80 : 0x9814181e), boost));
        c.drawCircle(x, y, r, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.8f * density);
        paint.setColor(withAlpha(editor || pressed ? 0xffbbf7d0 : 0x99ffffff, boost));
        c.drawCircle(x, y, r, paint);
    }

    private void drawHotbar(Canvas c) {
        float slotW = size * 1.18f;
        float slotH = size * 1.12f;
        float totalW = slotW * 9f;
        float leftX = cx(Id.HOTBAR) - totalW / 2f;
        float topY = cy(Id.HOTBAR) - slotH / 2f;
        float corner = 6 * density;

        rect.set(leftX, topY, leftX + totalW, topY + slotH);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(0xb816191e, editor ? 1f : 1f));
        c.drawRoundRect(rect, corner, corner, paint);

        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.4f * density);
        paint.setColor(withAlpha(editor ? 0xffa7fff1 : 0x99a0acbc, 1f));
        c.drawRoundRect(rect, corner, corner, paint);

        for (int i = 0; i < 9; i++) {
            float sx = leftX + i * slotW;
            if (i > 0) {
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(1f * density);
                paint.setColor(withAlpha(0x55a0acbc, 1f));
                c.drawLine(sx, topY + 3 * density, sx, topY + slotH - 3 * density, paint);
            }
            if (i == selectedSlot) {
                rect.set(sx + 1.5f * density, topY + 1.5f * density,
                        sx + slotW - 1.5f * density, topY + slotH - 1.5f * density);
                paint.setStyle(Paint.Style.FILL);
                paint.setColor(withAlpha(0x88384250, 1f));
                c.drawRoundRect(rect, 3 * density, 3 * density, paint);
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(1.8f * density);
                paint.setColor(withAlpha(0xffffffff, 1f));
                c.drawRoundRect(rect, 3 * density, 3 * density, paint);
            }
            paint.setStyle(Paint.Style.FILL);
            paint.setTextAlign(Paint.Align.CENTER);
            paint.setTextSize(11.5f * density);
            paint.setTypeface(android.graphics.Typeface.create("sans-serif-medium", 0));
            paint.setColor(withAlpha(i == selectedSlot ? 0xffffffff : 0xdde5e7eb, 1f));
            c.drawText(Integer.toString(i + 1), sx + slotW / 2f, topY + slotH / 2f + 4 * density, paint);
        }
    }

    private void drawJoystick(Canvas c) {
        float x = cx(Id.LEFT), y = cy(Id.LEFT), r = size * 1.95f;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(0x6614181e, 1f));
        c.drawCircle(x, y, r, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(1.6f * density);
        paint.setColor(withAlpha(editor ? 0xffa7fff1 : 0x77ffffff, 1f));
        c.drawCircle(x, y, r, paint);

        if (preset == Preset.BEDROCK_NEW) {
            // Subtle outer sprint arc indicator above the stick.
            rect.set(x - r * 0.85f, y - r * 0.85f, x + r * 0.85f, y + r * 0.85f);
            paint.setColor(withAlpha(0x55a7fff1, 1f));
            c.drawArc(rect, 225, 90, false, paint);
        }

        float kx = x, ky = y;
        for (Map.Entry<Integer, Id> entry : pointers.entrySet()) {
            if (entry.getValue() == Id.LEFT) {
                Float px = pointerX.get(entry.getKey()), py = pointerY.get(entry.getKey());
                if (px != null && py != null) {
                    float dx = px - x, dy = py - y, lim = r * 0.56f;
                    float dist = (float) Math.hypot(dx, dy);
                    if (dist > lim) { dx *= lim / dist; dy *= lim / dist; }
                    kx += dx; ky += dy;
                    break;
                }
            }
        }
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(withAlpha(editor ? 0xd936d5bd : 0xd0ffffff, 1f));
        c.drawCircle(kx, ky, size * 0.82f, paint);
    }

    private void drawIcon(Canvas c, Id id, float x, float y, float s) {
        paint.setColor(withAlpha(0xfff6f8fa, 1f));
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setStrokeJoin(Paint.Join.ROUND);
        iconPath.reset();
        switch (id) {
            case UP:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x, y - s * 0.65f);
                iconPath.lineTo(x - s * 0.68f, y + s * 0.52f);
                iconPath.lineTo(x + s * 0.68f, y + s * 0.52f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case DOWN:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x, y + s * 0.65f);
                iconPath.lineTo(x - s * 0.68f, y - s * 0.52f);
                iconPath.lineTo(x + s * 0.68f, y - s * 0.52f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case LEFT:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x - s * 0.65f, y);
                iconPath.lineTo(x + s * 0.52f, y - s * 0.68f);
                iconPath.lineTo(x + s * 0.52f, y + s * 0.68f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case RIGHT:
                paint.setStyle(Paint.Style.FILL);
                iconPath.moveTo(x + s * 0.65f, y);
                iconPath.lineTo(x - s * 0.52f, y - s * 0.68f);
                iconPath.lineTo(x - s * 0.52f, y + s * 0.68f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case JUMP:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(2.4f * density);
                c.drawLine(x, y + s * 0.68f, x, y - s * 0.62f, paint);
                iconPath.moveTo(x - s * 0.58f, y - s * 0.08f);
                iconPath.lineTo(x, y - s * 0.68f);
                iconPath.lineTo(x + s * 0.58f, y - s * 0.08f);
                c.drawPath(iconPath, paint);
                break;
            case SNEAK:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(2.1f * density);
                c.drawCircle(x, y - s * 0.45f, s * 0.24f, paint);
                iconPath.moveTo(x - s * 0.42f, y + s * 0.05f);
                iconPath.lineTo(x, y - s * 0.14f);
                iconPath.lineTo(x + s * 0.42f, y + s * 0.05f);
                iconPath.moveTo(x - s * 0.22f, y + s * 0.02f);
                iconPath.lineTo(x - s * 0.34f, y + s * 0.62f);
                iconPath.moveTo(x + s * 0.22f, y + s * 0.02f);
                iconPath.lineTo(x + s * 0.34f, y + s * 0.62f);
                c.drawPath(iconPath, paint);
                break;
            case ATTACK:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(2.3f * density);
                c.drawLine(x - s * 0.55f, y + s * 0.55f, x + s * 0.58f, y - s * 0.58f, paint);
                c.drawLine(x - s * 0.52f, y + s * 0.08f, x - s * 0.08f, y + s * 0.52f, paint);
                c.drawLine(x + s * 0.16f, y - s * 0.58f, x + s * 0.58f, y - s * 0.58f, paint);
                c.drawLine(x + s * 0.58f, y - s * 0.58f, x + s * 0.58f, y - s * 0.16f, paint);
                break;
            case PLACE:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(2.1f * density);
                iconPath.moveTo(x, y - s * 0.68f);
                iconPath.lineTo(x + s * 0.60f, y - s * 0.34f);
                iconPath.lineTo(x + s * 0.60f, y + s * 0.34f);
                iconPath.lineTo(x, y + s * 0.68f);
                iconPath.lineTo(x - s * 0.60f, y + s * 0.34f);
                iconPath.lineTo(x - s * 0.60f, y - s * 0.34f);
                iconPath.close();
                iconPath.moveTo(x - s * 0.60f, y - s * 0.34f);
                iconPath.lineTo(x, y);
                iconPath.lineTo(x + s * 0.60f, y - s * 0.34f);
                iconPath.moveTo(x, y);
                iconPath.lineTo(x, y + s * 0.68f);
                c.drawPath(iconPath, paint);
                break;
            case PAUSE:
                paint.setStyle(Paint.Style.FILL);
                c.drawRoundRect(new RectF(x - s * 0.45f, y - s * 0.55f, x - s * 0.12f, y + s * 0.55f), 2 * density, 2 * density, paint);
                c.drawRoundRect(new RectF(x + s * 0.12f, y - s * 0.55f, x + s * 0.45f, y + s * 0.55f), 2 * density, 2 * density, paint);
                break;
            case CHAT:
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(1.9f * density);
                iconPath.moveTo(x - s * 0.65f, y - s * 0.45f);
                iconPath.lineTo(x + s * 0.65f, y - s * 0.45f);
                iconPath.lineTo(x + s * 0.65f, y + s * 0.32f);
                iconPath.lineTo(x - s * 0.15f, y + s * 0.32f);
                iconPath.lineTo(x - s * 0.52f, y + s * 0.65f);
                iconPath.lineTo(x - s * 0.42f, y + s * 0.32f);
                iconPath.lineTo(x - s * 0.65f, y + s * 0.32f);
                iconPath.close();
                c.drawPath(iconPath, paint);
                break;
            case INVENTORY:
                paint.setStyle(Paint.Style.FILL);
                float dotR = Math.max(1.8f * density, s * 0.16f);
                c.drawCircle(x - s * 0.52f, y, dotR, paint);
                c.drawCircle(x, y, dotR, paint);
                c.drawCircle(x + s * 0.52f, y, dotR, paint);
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
            } else if (isJoystickMode() && hit == Id.LEFT) {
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
            float r = (id == Id.LEFT && isJoystickMode()) ? size * 2.1f : radius(id) * 1.28f;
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
            case INVENTORY: return 69;
            case ATTACK: return 0;
            case PLACE: return 1;
            case PAUSE: return 256;
            case CHAT: return 84;
            default: return -1;
        }
    }

    private void updateJoystick(int pointer, float x, float y) {
        float dx = x - cx(Id.LEFT), dy = y - cy(Id.LEFT), limit = size * 1.95f;
        if (dx * dx + dy * dy > limit * limit) {
            double s = limit / Math.sqrt(dx * dx + dy * dy);
            dx *= (float) s; dy *= (float) s;
        }
        setJoystickKey(pointer, 87, dy < -size * .35f);
        setJoystickKey(pointer, 83, dy > size * .35f);
        setJoystickKey(pointer, 65, dx < -size * .35f);
        setJoystickKey(pointer, 68, dx > size * .35f);
        setJoystickKey(pointer, KEY_SPRINT, preset == Preset.BEDROCK_NEW && dy < -size * 1.25f);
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
        prefs.edit().putString("touch.pos." + id.name().toLowerCase(Locale.ROOT), p[0] + "," + p[1]).apply();
    }

    private static float clamp(float n, float low, float high) { return Math.max(low, Math.min(high, n)); }
}
