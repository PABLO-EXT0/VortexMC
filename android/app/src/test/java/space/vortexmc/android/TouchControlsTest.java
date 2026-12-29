package space.vortexmc.android;

import static org.junit.Assert.*;
import android.view.MotionEvent;
import android.view.View;
import java.util.ArrayList;
import java.util.List;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, qualifiers = "mdpi")
public final class TouchControlsTest {
    @Before public void resetPreferences() {
        RuntimeEnvironment.getApplication().getSharedPreferences("game-controls", 0).edit().clear().commit();
    }

    private static final class Event {
        final int type, code, action;
        Event(int t, int c, int a) { type = t; code = c; action = a; }
    }

    private static TouchControls view(List<Event> events) {
        TouchControls v = new TouchControls(RuntimeEnvironment.getApplication(),
                (t, x, y, a) -> events.add(new Event(t, (int) x, a)));
        v.measure(View.MeasureSpec.makeMeasureSpec(800, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(450, View.MeasureSpec.EXACTLY));
        v.layout(0, 0, 800, 450);
        return v;
    }

    private static void touch(TouchControls v, int action, int pointer, float x, float y) {
        MotionEvent e = MotionEvent.obtain(1, 1, action, x, y, 0);
        v.onTouchEvent(e);
        e.recycle();
    }

    @Test public void presetsScaleAndOpacityPersistAndVisibilityClearsHeldInput() {
        List<Event> events = new ArrayList<>();
        TouchControls v = view(events);
        assertEquals(TouchControls.Preset.BEDROCK_NEW, v.getPreset());
        assertEquals(1.0f, v.getScale(), 0.001f);
        assertEquals(80, v.getOpacity());

        v.setPreset(TouchControls.Preset.BEDROCK_CLASSIC);
        v.setScale(1.25f);
        v.setOpacity(0);
        TouchControls restored = view(events);
        assertEquals(TouchControls.Preset.BEDROCK_CLASSIC, restored.getPreset());
        assertEquals(1.25f, restored.getScale(), 0.001f);
        assertEquals(0, restored.getOpacity());

        restored.setScale(1.0f);
        restored.setOpacity(80);
        assertEquals(View.VISIBLE, restored.getVisibility());
        // Jump default (.92, .78) in the 800x450 mdpi layout.
        touch(restored, MotionEvent.ACTION_DOWN, 0, 707, 338);
        assertEquals(1, events.size());
        assertEquals(32, events.get(0).code);
        assertEquals(1, events.get(0).action);
        restored.setVisible(false);
        assertEquals(View.GONE, restored.getVisibility());
        assertEquals(2, events.size());
        assertEquals(0, events.get(1).action);
    }

    @Test public void editorMovesAndPersistsButtonPosition() {
        List<Event> events = new ArrayList<>();
        TouchControls v = view(events);
        v.setEditorEnabled(true);
        assertTrue(v.isEditorEnabled());
        touch(v, MotionEvent.ACTION_DOWN, 0, 681, 319);
        touch(v, MotionEvent.ACTION_MOVE, 0, 720, 350);
        touch(v, MotionEvent.ACTION_UP, 0, 720, 350);
        v.setEditorEnabled(false);
        TouchControls restored = view(events);
        touch(restored, MotionEvent.ACTION_DOWN, 1, 720, 350);
        assertEquals(1, events.size());
        assertEquals(32, events.get(0).code);
        restored.releaseAll();
    }

    @Test public void attackPlaceAndPauseUseExpectedCodes() {
        List<Event> events = new ArrayList<>();
        TouchControls v = view(events);
        // Attack (.84, .68), Place (.92, .57), Pause (.56, .05) in the safe content rect.
        touch(v, MotionEvent.ACTION_DOWN, 0, 648, 298);
        touch(v, MotionEvent.ACTION_UP, 0, 648, 298);
        touch(v, MotionEvent.ACTION_DOWN, 1, 707, 253);
        touch(v, MotionEvent.ACTION_UP, 1, 707, 253);
        touch(v, MotionEvent.ACTION_DOWN, 2, 444, 44);
        touch(v, MotionEvent.ACTION_UP, 2, 444, 44);
        assertEquals(6, events.size());
        assertEquals(1, events.get(0).type);
        assertEquals(0, events.get(0).code);
        assertEquals(1, events.get(2).type);
        assertEquals(1, events.get(2).code);
        assertEquals(2, events.get(4).type);
        assertEquals(256, events.get(4).code);
    }
}
