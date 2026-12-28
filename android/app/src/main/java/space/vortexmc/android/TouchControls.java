package space.vortexmc.android;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.view.MotionEvent;
import android.view.View;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Configurable, multi-touch game controls. Coordinates sent to Sink are GLFW input codes. */
public final class TouchControls extends View {
    public interface Sink { void input(int type, double x, double y, int action); }
    public enum Preset { D_PAD, JOYSTICK }
    private enum Id { UP, DOWN, LEFT, RIGHT, JUMP, SNEAK, INVENTORY, ATTACK, PLACE, PAUSE, HOTBAR }
    private static final int KEY = 2, MOUSE = 1;
    private static final int[] HOTBAR_KEYS = {49,50,51,52,53,54,55,56,57};
    private final Sink sink;
    private final SharedPreferences prefs;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Map<Id, float[]> positions = new EnumMap<>(Id.class);
    private final Map<Integer, Id> pointers = new HashMap<>();
    private final Map<Integer, Integer> pointerCodes = new HashMap<>();
    private final Map<Integer, Integer> held = new HashMap<>();
    private final Map<Integer, Integer> heldTypes = new HashMap<>();
    private final Map<Integer, Float> pointerX = new HashMap<>(), pointerY = new HashMap<>();
    private Preset preset;
    private boolean editor;
    private float safeLeft, safeTop, safeRight, safeBottom, density, size;
    private Id dragging;
    private final Map<Integer,float[]> lookPointers = new HashMap<>();

    public TouchControls(Context context, Sink sink) {
        super(context);
        if (sink == null) throw new IllegalArgumentException("Sink is required");
        this.sink = sink;
        density = getResources().getDisplayMetrics().density;
        size = 30 * density;
        prefs = context.getSharedPreferences("game-controls", Context.MODE_PRIVATE);
        preset = Preset.values()[Math.max(0, Math.min(Preset.values().length - 1,
                prefs.getInt("touch.preset", 0)))];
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

    public void setPreset(Preset value) {
        if (value == null) throw new IllegalArgumentException("Preset is required");
        if (preset == value) return;
        releaseAll();
        preset = value;
        prefs.edit().putInt("touch.preset", value.ordinal()).apply();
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
        for (Integer code : new ArrayList<>(held.keySet()))
            sink.input(heldTypes.getOrDefault(code,KEY), code, 0, 0);
        held.clear(); heldTypes.clear(); pointers.clear(); pointerCodes.clear(); pointerX.clear(); pointerY.clear(); joystickKeys.clear(); lookPointers.clear(); dragging = null;
    }

    @Override public void onWindowFocusChanged(boolean hasWindowFocus) {
        super.onWindowFocusChanged(hasWindowFocus);
        if (!hasWindowFocus) releaseAll();
    }

    private void loadPositions() {
        float[][] defaults = {{.12f,.62f},{.12f,.82f},{.06f,.72f},{.18f,.72f},{.84f,.72f},
                {.72f,.87f},{.58f,.12f},{.90f,.48f},{.90f,.63f},{.96f,.10f},{.52f,.91f}};
        Id[] ids = Id.values();
        for (int i=0;i<ids.length;i++) {
            String key = "touch.pos." + ids[i].name().toLowerCase(java.util.Locale.ROOT);
            String saved = prefs.getString(key, null);
            float x=defaults[i][0], y=defaults[i][1];
            if (saved != null) try { String[] parts=saved.split(","); x=Float.parseFloat(parts[0]); y=Float.parseFloat(parts[1]); }
            catch (RuntimeException ignored) { x=defaults[i][0]; y=defaults[i][1]; }
            positions.put(ids[i], new float[]{clamp(x,.04f,.96f),clamp(y,.06f,.94f)});
        }
    }

    private float left() { return safeLeft + size + 8*density; }
    private float top() { return safeTop + size + 8*density; }
    private float right() { return Math.max(left(), getWidth()-safeRight-size-8*density); }
    private float bottom() { return Math.max(top(), getHeight()-safeBottom-size-8*density); }
    private float cx(Id id) { return left() + positions.get(id)[0]*(right()-left()); }
    private float cy(Id id) { return top() + positions.get(id)[1]*(bottom()-top()); }
    private float radius(Id id) { return id == Id.HOTBAR ? size*.66f : size; }

    @Override protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (getVisibility()!=VISIBLE) return;
        if (preset==Preset.D_PAD) {
            drawButton(canvas,Id.UP,"▲"); drawButton(canvas,Id.DOWN,"▼");
            drawButton(canvas,Id.LEFT,"◀"); drawButton(canvas,Id.RIGHT,"▶");
        } else drawJoystick(canvas);
        drawButton(canvas,Id.JUMP,"JUMP"); drawButton(canvas,Id.SNEAK,"SNEAK");
        drawButton(canvas,Id.INVENTORY,"INV"); drawButton(canvas,Id.ATTACK,"⚔");
        drawButton(canvas,Id.PLACE,"USE"); drawButton(canvas,Id.PAUSE,"Ⅱ");
        for (int i=0;i<9;i++) drawHotbar(canvas,i);
        if (editor) {
            paint.setColor(0xee17212b); paint.setStyle(Paint.Style.FILL);
            canvas.drawRoundRect(new RectF(getWidth()/2f-105*density, safeTop+6*density,
                    getWidth()/2f+105*density, safeTop+38*density), 14*density,14*density,paint);
            paint.setColor(0xffffffff); paint.setTextAlign(Paint.Align.CENTER); paint.setTextSize(12*density);
            canvas.drawText("DRAG CONTROLS  ·  TAP PRESET IN MENU",getWidth()/2f,safeTop+27*density,paint);
        }
    }

    private void drawButton(Canvas c, Id id, String label) {
        float x=cx(id), y=cy(id), r=radius(id);
        paint.setStyle(Paint.Style.FILL); paint.setColor(editor?0xb936d5bd:0x843b4755);
        c.drawCircle(x,y,r,paint); paint.setStyle(Paint.Style.STROKE); paint.setStrokeWidth(1.5f*density);
        paint.setColor(editor?0xffa7fff1:0xaaddf1ff); c.drawCircle(x,y,r,paint);
        paint.setStyle(Paint.Style.FILL); paint.setTextAlign(Paint.Align.CENTER);
        paint.setTextSize((label.length()>4?9:13)*density); paint.setTypeface(android.graphics.Typeface.create("sans-serif-medium",0));
        paint.setColor(0xfff4f8fb); c.drawText(label,x,y+4*density,paint);
    }

    private void drawHotbar(Canvas c,int slot) {
        float x=cx(Id.HOTBAR)+(slot-4)*size*1.38f, y=cy(Id.HOTBAR), r=size*.55f;
        paint.setStyle(Paint.Style.FILL); paint.setColor(0x863b4755); c.drawCircle(x,y,r,paint);
        paint.setStyle(Paint.Style.STROKE); paint.setStrokeWidth(density); paint.setColor(0xaaddf1ff); c.drawCircle(x,y,r,paint);
        paint.setStyle(Paint.Style.FILL); paint.setTextAlign(Paint.Align.CENTER); paint.setTextSize(12*density);
        paint.setColor(0xfff4f8fb); c.drawText(Integer.toString(slot+1),x,y+4*density,paint);
    }

    private void drawJoystick(Canvas c) {
            float x=cx(Id.LEFT),y=cy(Id.LEFT),r=size*1.55f;
        paint.setStyle(Paint.Style.FILL); paint.setColor(0x593b4755); c.drawCircle(x,y,r,paint);
        paint.setStyle(Paint.Style.STROKE); paint.setStrokeWidth(1.5f*density); paint.setColor(0xaaddf1ff); c.drawCircle(x,y,r,paint);
        // The visual knob follows the active joystick finger, bounded to the base ring.
        for(Map.Entry<Integer,Id> entry:pointers.entrySet()) if(entry.getValue()==Id.LEFT) {
            Float px=pointerX.get(entry.getKey()),py=pointerY.get(entry.getKey());
            if(px!=null&&py!=null){float dx=px-x,dy=py-y,lim=size*.82f,dist=(float)Math.hypot(dx,dy);
                if(dist>lim){dx*=lim/dist;dy*=lim/dist;} x+=dx;y+=dy;break;}
        }
        paint.setStyle(Paint.Style.FILL); paint.setColor(0xb936d5bd); c.drawCircle(x,y,size*.72f,paint);
        paint.setColor(0xfff4f8fb); paint.setTextAlign(Paint.Align.CENTER); paint.setTextSize(11*density);
        c.drawText("MOVE",x,y+r+15*density,paint);
    }

    @Override public boolean onTouchEvent(MotionEvent e) {
        int action=e.getActionMasked(), index=e.getActionIndex(), id=e.getPointerId(index);
        if (editor) {
            if(action==MotionEvent.ACTION_DOWN || action==MotionEvent.ACTION_POINTER_DOWN) {
                dragging=nearest(e.getX(index),e.getY(index)); return dragging!=null;
            }
            if(action==MotionEvent.ACTION_MOVE && dragging!=null) {
                float[] p=positions.get(dragging); p[0]=clamp((e.getX()-left())/Math.max(1,right()-left()),.02f,.98f);
                p[1]=clamp((e.getY()-top())/Math.max(1,bottom()-top()),.02f,.98f); invalidate(); return true;
            }
            if(action==MotionEvent.ACTION_UP || action==MotionEvent.ACTION_POINTER_UP || action==MotionEvent.ACTION_CANCEL) {
                if(dragging!=null) savePosition(dragging); dragging=null; return true;
            }
            return dragging!=null;
        }
        if(action==MotionEvent.ACTION_DOWN || action==MotionEvent.ACTION_POINTER_DOWN) {
            float x=e.getX(index),y=e.getY(index); Id hit=nearest(x,y);
            if(hit==null) {
                if(action==MotionEvent.ACTION_POINTER_DOWN && !pointers.isEmpty()) { lookPointers.put(id,new float[]{x,y}); return true; }
                return false;
            }
            pointers.put(id,hit); pointerX.put(id,x); pointerY.put(id,y);
            if(hit==Id.HOTBAR) {
                int slot=Math.max(0,Math.min(8,Math.round((x-cx(Id.HOTBAR))/(size*1.38f))+4));
                pointerCodes.put(id,HOTBAR_KEYS[slot]); pressCode(KEY,HOTBAR_KEYS[slot]);
            } else if(preset==Preset.JOYSTICK && hit==Id.LEFT) updateJoystick(id,x,y); else press(hit);
            invalidate(); return true;
        }
        if(action==MotionEvent.ACTION_MOVE) {
            for(int i=0;i<e.getPointerCount();i++) { int pid=e.getPointerId(i); Id hit=pointers.get(pid);
                if(hit!=null) { pointerX.put(pid,e.getX(i)); pointerY.put(pid,e.getY(i));
                    if(preset==Preset.JOYSTICK && hit==Id.LEFT) updateJoystick(pid,e.getX(i),e.getY(i)); }
                else if(lookPointers.containsKey(pid)) { float[] old=lookPointers.get(pid); float nx=e.getX(i),ny=e.getY(i);
                    sink.input(0,nx-old[0],ny-old[1],2); old[0]=nx;old[1]=ny; }
            } invalidate(); return !pointers.isEmpty()||!lookPointers.isEmpty();
        }
        if(action==MotionEvent.ACTION_UP || action==MotionEvent.ACTION_POINTER_UP) {
            Id hit=pointers.remove(id); pointerX.remove(id); pointerY.remove(id);
            if(hit==null && lookPointers.remove(id)!=null) return true;
            if(hit!=null) { Integer selected=pointerCodes.remove(id);
                if(selected!=null) releaseCode(KEY,selected);
                else if(preset==Preset.JOYSTICK && hit==Id.LEFT) clearJoystick(id); else release(hit);
                invalidate(); return true; }
        }
        if(action==MotionEvent.ACTION_CANCEL) { releaseAll(); invalidate(); return true; }
        return false;
    }

    private Id nearest(float x,float y) {
        Id best=null; float distance=Float.MAX_VALUE;
        for(Id id:Id.values()) {
            if(id==Id.UP||id==Id.DOWN||id==Id.RIGHT) continue;
            float bx=cx(id), by=cy(id), r=radius(id)*(id==Id.LEFT&&preset==Preset.JOYSTICK?1.62f:1.4f);
            if(id==Id.HOTBAR) {
                for(int slot=0;slot<9;slot++){float hx=cx(id)+(slot-4)*size*1.38f,hy=cy(id),hr=size*.75f;
                    float hd=(x-hx)*(x-hx)+(y-hy)*(y-hy);if(hd<hr*hr&&hd<distance){distance=hd;best=id;}}
                continue;
            }
            float d=(x-bx)*(x-bx)+(y-by)*(y-by);
            if(d<r*r && d<distance) {distance=d;best=id;}
        }
        if(preset==Preset.D_PAD) for(Id id:new Id[]{Id.UP,Id.DOWN,Id.LEFT,Id.RIGHT}) {
            float d=(x-cx(id))*(x-cx(id))+(y-cy(id))*(y-cy(id)); if(d<(size*1.35f)*(size*1.35f)&&d<distance){distance=d;best=id;}
        }
        return best;
    }

    private void press(Id id) { pressCode(type(id),code(id)); }
    private void pressCode(int type,int code) { if(code<0)return;
        int count=held.getOrDefault(code,0); held.put(code,count+1); heldTypes.put(code,type); if(count==0)sink.input(type,code,0,1); }
    private void release(Id id) { releaseCode(type(id),code(id)); }
    private void releaseCode(int type,int code) { if(code<0)return; int count=held.getOrDefault(code,0);
        if(count<=1){if(count==1)sink.input(heldTypes.getOrDefault(code,type),code,0,0);held.remove(code);heldTypes.remove(code);}else held.put(code,count-1); }
    private int type(Id id) { return id==Id.ATTACK||id==Id.PLACE?MOUSE:KEY; }
    private int code(Id id) { switch(id) {
        case UP:return 87; case DOWN:return 83; case LEFT:return 65; case RIGHT:return 68;
        case JUMP:return 32; case SNEAK:return 340; case INVENTORY:return 69;
        case ATTACK:return 0; case PLACE:return 1; case PAUSE:return 256;
        default:return -1;
    }}
    private void updateJoystick(int pointer,float x,float y) {
        float dx=x-cx(Id.LEFT),dy=y-cy(Id.LEFT),limit=size*1.55f;
        if(dx*dx+dy*dy>limit*limit){double scale=limit/(float)Math.sqrt(dx*dx+dy*dy);dx*=scale;dy*=scale;}
        setJoystickKey(pointer,87,dy < -size*.38f); setJoystickKey(pointer,83,dy > size*.38f);
        setJoystickKey(pointer,65,dx < -size*.38f); setJoystickKey(pointer,68,dx > size*.38f);
    }
    private final Map<Integer,List<Integer>> joystickKeys=new HashMap<>();
    private void setJoystickKey(int pointer,int key,boolean down) {
        List<Integer> keys=joystickKeys.computeIfAbsent(pointer,k->new ArrayList<>()); boolean has=keys.contains(key);
        if(down&&!has){keys.add(key);int n=held.getOrDefault(key,0);held.put(key,n+1);heldTypes.put(key,KEY);if(n==0)sink.input(KEY,key,0,1);}
        else if(!down&&has){keys.remove((Integer)key);int n=held.getOrDefault(key,0);if(n<=1){held.remove(key);heldTypes.remove(key);sink.input(KEY,key,0,0);}else held.put(key,n-1);}
    }
    private void clearJoystick(int pointer) { List<Integer> pressed=joystickKeys.remove(pointer); if(pressed==null)return; for(int key:new ArrayList<>(pressed)) {
        int n=held.getOrDefault(key,0);if(n<=1){held.remove(key);heldTypes.remove(key);sink.input(KEY,key,0,0);}else held.put(key,n-1);
    } }
    private void savePosition(Id id) { float[] p=positions.get(id); prefs.edit().putString("touch.pos."+id.name().toLowerCase(java.util.Locale.ROOT),p[0]+","+p[1]).apply(); }
    private static float clamp(float n,float low,float high){return Math.max(low,Math.min(high,n));}
}
