package com.genymobile.scrcpy.control;

import com.genymobile.scrcpy.util.Ln;
import com.genymobile.scrcpy.display.DisplayInfo;
import com.genymobile.scrcpy.wrappers.ServiceManager;
import android.content.ComponentName;
import android.os.Build;
import android.view.MotionEvent;
import java.lang.reflect.Method;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/** Session-only workaround for Samsung's stuck secondary-display overview. */
public final class RecentsRecovery {
    private static final AtomicBoolean PENDING = new AtomicBoolean();
    // The scrcpy controller is the sole caller of onTouch.
    private static int downDisplay = -1;
    private static int downX;
    private static int downY;
    private static long downPointer;

    private RecentsRecovery() { }

    public static void onTouch(int displayId, int action, long pointer, int x, int y, int button) {
        if (!supportsDisplay(displayId)) {
            return;
        }
        boolean primary = button == 0 || button == MotionEvent.BUTTON_PRIMARY;
        if (action == MotionEvent.ACTION_DOWN) {
            downDisplay = primary ? displayId : -1;
            downPointer = pointer;
            downX = x;
            downY = y;
            return;
        }
        boolean tap = action == MotionEvent.ACTION_UP && primary && displayId == downDisplay && pointer == downPointer;
        downDisplay = -1;
        if (!tap) {
            return;
        }
        DisplayInfo display = ServiceManager.getDisplayManager().getDisplayInfo(displayId);
        if (display == null) {
            return;
        }
        int dpi = display.getDpi();
        float slop = 8 * (dpi / 160f);
        if (Math.abs(x - downX) > slop || Math.abs(y - downY) > slop) {
            return;
        }
        int height = display.getSize().getHeight();
        if (isHomeOrBack(x, y, height, dpi) || (isOutsideOverview(x, y, display) && isOutsideOverview(downX, downY, display))) {
            schedule(displayId);
        }
    }

    private static boolean isOutsideOverview(int x, int y, DisplayInfo display) {
        // Observed One UI 9 layout at 1080p/160 dpi. Leave a margin around the
        // card and leave the entire taskbar to Android. Other sizes are unverified.
        if (display.getDpi() != 160 || display.getSize().getWidth() != 1920 || display.getSize().getHeight() != 1080) {
            return false;
        }
        return y < 1000 && (x < 460 || x > 1460 || y < 40 || y > 985);
    }

    private static boolean supportsDisplay(int displayId) {
        return displayId > 0 && Build.VERSION.SDK_INT >= 37 && "samsung".equalsIgnoreCase(Build.MANUFACTURER);
    }

    // This client's tested Samsung three-button navigation layout, in dp.
    // The Recents button at x=53dp is deliberately excluded.
    public static boolean isHomeOrBack(int x, int y, int height, int dpi) {
        float scale = dpi / 160f;
        return scale > 0 && y >= height - 48 * scale && y < height
                && x >= 80 * scale && x <= 178 * scale;
    }

    public static void schedule(final int displayId) {
        if (!supportsDisplay(displayId) || !PENDING.compareAndSet(false, true)) {
            return;
        }
        Thread worker = new Thread(() -> {
            try {
                Thread.sleep(200); // Let normal Home/Back handling finish first.
                dismiss(displayId);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (ReflectiveOperationException e) {
                Ln.w("Samsung overview recovery unavailable: " + e.getClass().getSimpleName());
            } finally {
                PENDING.set(false);
            }
        }, "dex-overview-recovery");
        worker.setDaemon(true);
        worker.start();
    }

    private static void dismiss(int displayId) throws ReflectiveOperationException {
        Class<?> atm = Class.forName("android.app.ActivityTaskManager");
        Object service = atm.getMethod("getService").invoke(null);
        Method getTasks = service.getClass().getMethod("getTasks", int.class, boolean.class, boolean.class, int.class);
        List<?> tasks = (List<?>) getTasks.invoke(service, 100, false, false, displayId);
        for (Object task : tasks) {
            int taskDisplay = task.getClass().getField("displayId").getInt(task);
            ComponentName top = (ComponentName) task.getClass().getField("topActivity").get(task);
            // Never finish an application task or a task from the phone display.
            if (taskDisplay == displayId && top != null
                    && "com.sec.android.app.launcher".equals(top.getPackageName())
                    && "com.android.quickstep.RecentsActivity".equals(top.getClassName())) {
                int taskId = task.getClass().getField("taskId").getInt(task);
                service.getClass().getMethod("removeTask", int.class).invoke(service, taskId);
                Ln.i("Dismissed stuck Samsung overview on display " + displayId);
                return;
            }
        }
    }

    // Explicit integration-test entry point, same scope as the navigation hook.
    public static void main(String[] args) throws Exception {
        int displayId = Integer.parseInt(args[0]);
        if (!supportsDisplay(displayId)) {
            throw new IllegalArgumentException("Only Samsung secondary displays on Android 17+");
        }
        dismiss(displayId);
    }
}
