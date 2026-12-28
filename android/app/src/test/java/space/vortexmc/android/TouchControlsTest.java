package space.vortexmc.android;

import static org.junit.Assert.*;
import android.view.MotionEvent;
import android.view.View;
import java.util.ArrayList;
import java.util.List;
import org.junit.Test;
import org.junit.Before;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=35, qualifiers="mdpi")
public final class TouchControlsTest {
    @Before public void resetPreferences() {
        RuntimeEnvironment.getApplication().getSharedPreferences("game-controls",0).edit().clear().commit();
    }

    private static final class Event { final int type,code,action; Event(int t,int c,int a){type=t;code=c;action=a;} }
    private static TouchControls view(List<Event> events) {
        TouchControls v=new TouchControls(RuntimeEnvironment.getApplication(),(t,x,y,a)->events.add(new Event(t,(int)x,a)));
        v.measure(View.MeasureSpec.makeMeasureSpec(800,View.MeasureSpec.EXACTLY),View.MeasureSpec.makeMeasureSpec(450,View.MeasureSpec.EXACTLY));
        v.layout(0,0,800,450); return v;
    }
    private static void touch(TouchControls v,int action,int pointer,float x,float y) {
        MotionEvent e=MotionEvent.obtain(1,1,action,x,y,0); v.onTouchEvent(e); e.recycle();
    }

    @Test public void presetsPersistAndVisibilityClearsHeldInput() {
        List<Event> events=new ArrayList<>(); TouchControls v=view(events);
        assertEquals(TouchControls.Preset.D_PAD,v.getPreset());
        v.setPreset(TouchControls.Preset.JOYSTICK);
        TouchControls restored=view(events);
        assertEquals(TouchControls.Preset.JOYSTICK,restored.getPreset());
        assertEquals(View.VISIBLE,v.getVisibility());
        // Jump is centered at its normalized default (.84, .72) within the safe content rectangle.
        touch(v,MotionEvent.ACTION_DOWN,0,647,307);
        assertEquals(1,events.size()); assertEquals(32,events.get(0).code); assertEquals(1,events.get(0).action);
        v.setVisible(false);
        assertEquals(View.GONE,v.getVisibility());
        assertEquals(2,events.size()); assertEquals(0,events.get(1).action);
    }

    @Test public void editorMovesAndPersistsButtonPosition() {
        List<Event> events=new ArrayList<>(); TouchControls v=view(events);
        v.setEditorEnabled(true); assertTrue(v.isEditorEnabled());
        touch(v,MotionEvent.ACTION_DOWN,0,647,307);
        touch(v,MotionEvent.ACTION_MOVE,0,700,340);
        touch(v,MotionEvent.ACTION_UP,0,700,340);
        v.setEditorEnabled(false);
        TouchControls restored=view(events);
        // Moved jump must now be hit at the stored position.
        touch(restored,MotionEvent.ACTION_DOWN,1,700,340);
        assertEquals(1,events.size()); assertEquals(32,events.get(0).code);
        restored.releaseAll();
    }

    @Test public void attackAndPlaceUseMouseButtonsAndPauseUsesEscape() {
        List<Event> events=new ArrayList<>(); TouchControls v=view(events);
        touch(v,MotionEvent.ACTION_DOWN,0,690,217); touch(v,MotionEvent.ACTION_UP,0,690,217);
        touch(v,MotionEvent.ACTION_DOWN,1,690,273); touch(v,MotionEvent.ACTION_UP,1,690,273);
        touch(v,MotionEvent.ACTION_DOWN,2,734,72); touch(v,MotionEvent.ACTION_UP,2,734,72);
        assertEquals(6,events.size());
        assertEquals(1,events.get(0).type); assertEquals(0,events.get(0).code);
        assertEquals(1,events.get(2).type); assertEquals(1,events.get(2).code);
        assertEquals(2,events.get(4).type); assertEquals(256,events.get(4).code);
    }
}
