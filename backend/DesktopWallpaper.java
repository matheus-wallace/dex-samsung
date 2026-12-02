package com.genymobile.scrcpy.video;

import com.genymobile.scrcpy.FakeContext;
import com.genymobile.scrcpy.util.Ln;

import android.app.WallpaperManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.RectF;
import android.os.Build;
import android.os.ParcelFileDescriptor;
import android.view.Surface;

import java.io.IOException;
import java.lang.reflect.Field;

/** Keeps a snapshot of the static home wallpaper behind the virtual desktop. */
public final class DesktopWallpaper implements AutoCloseable {
    private static final String NAME = "DeX Ubuntu Wallpaper";
    private final int width;
    private final int height;
    private Object layer;
    private Object queue;

    private DesktopWallpaper(int width, int height) {
        this.width = width;
        this.height = height;
    }

    public static DesktopWallpaper open(int displayId, int width, int height) {
        if (Build.VERSION.SDK_INT < 37 || displayId <= 0 || !"samsung".equalsIgnoreCase(Build.MANUFACTURER)) {
            return null;
        }
        DesktopWallpaper wallpaper = new DesktopWallpaper(width, height);
        try {
            Bitmap image = readHomeWallpaper();
            if (image == null) {
                return null;
            }
            try {
                wallpaper.render(displayId, image);
            } finally {
                image.recycle();
            }
            Ln.i("Static home wallpaper displayed on the virtual desktop");
            return wallpaper;
        } catch (ReflectiveOperationException | IOException | RuntimeException e) {
            wallpaper.close();
            Ln.w("Desktop wallpaper unavailable: " + e.getClass().getSimpleName());
            return null;
        }
    }

    public boolean matches(int width, int height) {
        return this.width == width && this.height == height;
    }

    private static Bitmap readHomeWallpaper() throws ReflectiveOperationException, IOException {
        FakeContext shellContext = FakeContext.get();
        WallpaperManager manager = WallpaperManager.getInstance(shellContext);
        Field context = WallpaperManager.class.getDeclaredField("mContext");
        context.setAccessible(true);
        Object previous = context.get(manager);
        ParcelFileDescriptor file;
        // Android's cached WallpaperManager normally carries the system context.
        // The authorized ADB server must identify itself as com.android.shell.
        synchronized (manager) {
            context.set(manager, shellContext);
            try {
                file = manager.getWallpaperFile(WallpaperManager.FLAG_SYSTEM);
            } finally {
                context.set(manager, previous);
            }
        }
        if (file == null) {
            return null;
        }
        try (ParcelFileDescriptor descriptor = file) {
            return BitmapFactory.decodeFileDescriptor(descriptor.getFileDescriptor());
        }
    }

    private void render(int displayId, Bitmap image) throws ReflectiveOperationException {
        Class<?> displayManager = Class.forName("android.hardware.display.DisplayManagerGlobal");
        Object manager = displayManager.getMethod("getInstance").invoke(null);
        Object info = displayManager.getMethod("getDisplayInfo", int.class).invoke(manager, displayId);
        if (info == null) {
            throw new IllegalStateException("Virtual display has already been removed");
        }
        int stack = info.getClass().getField("layerStack").getInt(info);
        if (stack != displayId) {
            throw new IllegalStateException("Virtual display has no independent layer stack");
        }

        Class<?> builderClass = Class.forName("android.view.SurfaceControl$Builder");
        Class<?> surfaceControl = Class.forName("android.view.SurfaceControl");
        Object builder = builderClass.getConstructor().newInstance();
        builderClass.getMethod("setName", String.class).invoke(builder, NAME);
        layer = builderClass.getMethod("build").invoke(builder);
        Class<?> queueClass = Class.forName("android.graphics.BLASTBufferQueue");
        queue = queueClass.getConstructor(String.class, boolean.class).newInstance(NAME, true);
        queueClass.getMethod("update", surfaceControl, int.class, int.class, int.class)
                .invoke(queue, layer, width, height, PixelFormat.RGBA_8888);

        Surface surface = (Surface) queueClass.getMethod("createSurface").invoke(queue);
        try {
            Canvas canvas = surface.lockCanvas(null);
            try {
                canvas.drawColor(Color.BLACK);
                // Fill as much of the desktop as possible without enlarging the source.
                float coverScale = Math.max((float) width / image.getWidth(), (float) height / image.getHeight());
                float scale = Math.min(1f, coverScale);
                float w = image.getWidth() * scale;
                float h = image.getHeight() * scale;
                // Align the bitmap to whole pixels, including with odd-sized displays.
                int left = Math.round((width - w) / 2);
                int top = Math.round((height - h) / 2);
                RectF dst = new RectF(left, top, left + w, top + h);
                canvas.drawBitmap(image, null, dst, new Paint(Paint.FILTER_BITMAP_FLAG));
            } finally {
                surface.unlockCanvasAndPost(canvas);
            }
        } finally {
            surface.release();
        }

        Class<?> transaction = Class.forName("android.view.SurfaceControl$Transaction");
        Object tx = transaction.getConstructor().newInstance();
        try {
            transaction.getMethod("setLayerStack", surfaceControl, int.class).invoke(tx, layer, stack);
            transaction.getMethod("setLayer", surfaceControl, int.class).invoke(tx, layer, -10000);
            transaction.getMethod("show", surfaceControl).invoke(tx, layer);
            transaction.getMethod("apply").invoke(tx);
        } finally {
            transaction.getMethod("close").invoke(tx);
        }
    }

    @Override
    public void close() {
        release(queue, "destroy");
        queue = null;
        release(layer, "release");
        layer = null;
    }

    private static void release(Object object, String method) {
        if (object == null) {
            return;
        }
        try {
            object.getClass().getMethod(method).invoke(object);
        } catch (ReflectiveOperationException | RuntimeException e) {
            Ln.w("Could not release wallpaper layer: " + e.getClass().getSimpleName());
        }
    }
}
