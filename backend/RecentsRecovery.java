package com.genymobile.scrcpy.control;

import com.genymobile.scrcpy.util.Ln;
import android.content.ComponentName;
import android.os.Build;
import java.lang.reflect.Method;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/** Session-only workaround for Samsung's stuck secondary-display overview. */
public final class RecentsRecovery {
    private static final AtomicBoolean PENDING = new AtomicBoolean();

    private RecentsRecovery() { }

    // This client's tested Samsung three-button navigation layout, in dp.
    // The Recents button at x=53dp is deliberately excluded.
    public static boolean isHomeOrBack(int x, int y, int height, int dpi) {
        float scale = dpi / 160f;
        return scale > 0 && y >= height - 48 * scale && y < height
                && x >= 80 * scale && x <= 178 * scale;
    }

    public static void schedule(final int displayId) {
        if (displayId <= 0 || Build.VERSION.SDK_INT < 37
                || !"samsung".equalsIgnoreCase(Build.MANUFACTURER)
                || !PENDING.compareAndSet(false, true)) {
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
        if (displayId <= 0 || Build.VERSION.SDK_INT < 37 || !"samsung".equalsIgnoreCase(Build.MANUFACTURER)) {
            throw new IllegalArgumentException("Only Samsung secondary displays on Android 17+");
        }
        dismiss(displayId);
    }
}
