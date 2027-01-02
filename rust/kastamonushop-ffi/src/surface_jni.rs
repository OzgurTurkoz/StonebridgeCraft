//! Panic-safe JNI bridge connecting Android's `SurfaceView` (`android.view.Surface`) directly to
//! `VulkanRenderer` via `ANativeWindow` and `raw-window-handle`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use jni::JNIEnv;
use jni::objects::{JClass, JObject};
use jni::sys::{jboolean, jfloat, jint, JNI_FALSE, JNI_TRUE};
use ndk::native_window::NativeWindow;
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use crate::renderer::{ViewportCamera, VulkanRenderer};
use crate::{SendNativeWindow, runtime, set_gpu_error};

fn panic_payload_to_string(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "Unknown Rust panic".to_string()
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativeAttachSurface(
    env: JNIEnv,
    _class: JClass,
    surface: JObject,
    width: jint,
    height: jint,
) -> jboolean {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let rt = runtime();
        *rt.renderer.lock() = None;
        *rt.native_window.lock() = None;

        let raw_env = env.get_native_interface();
        let Some(native_window) = (unsafe { NativeWindow::from_surface(raw_env, surface.as_raw()) }) else {
            set_gpu_error("ANativeWindow_fromSurface returned null");
            return JNI_FALSE;
        };

        let Some(a_native_window) = NonNull::new(native_window.ptr().as_ptr().cast()) else {
            set_gpu_error("ANativeWindow pointer was null");
            return JNI_FALSE;
        };

        let raw_window = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(a_native_window));
        let raw_display = RawDisplayHandle::Android(AndroidDisplayHandle::new());

        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(raw_display),
            raw_window_handle: raw_window,
        };

        match VulkanRenderer::new(target, width.max(1) as u32, height.max(1) as u32) {
            Ok(renderer) => {
                *rt.native_window.lock() = Some(SendNativeWindow(native_window));
                *rt.renderer.lock() = Some(renderer);
                *rt.last_gpu_error.lock() = None;
                rt.engine.lock().mark_full_dirty();
                log::info!("StonebridgeCraft: Vulkan Surface attached ({}x{})", width, height);
                JNI_TRUE
            }
            Err(e) => {
                set_gpu_error(format!("VulkanRenderer init failed: {e}"));
                JNI_FALSE
            }
        }
    }));

    match res {
        Ok(v) => v,
        Err(p) => {
            set_gpu_error(format!("Panic in nativeAttachSurface: {}", panic_payload_to_string(p)));
            JNI_FALSE
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativeResizeSurface(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(renderer) = runtime().renderer.lock().as_mut() {
            renderer.resize(width.max(1) as u32, height.max(1) as u32);
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativeDetachSurface(
    _env: JNIEnv,
    _class: JClass,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let rt = runtime();
        *rt.renderer.lock() = None;
        *rt.native_window.lock() = None;
        log::info!("StonebridgeCraft: Vulkan Surface detached cleanly");
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativeSetCamera(
    _env: JNIEnv,
    _class: JClass,
    pan_x: jfloat,
    pan_y: jfloat,
    zoom: jfloat,
    rotation_rad: jfloat,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        *runtime().camera.lock() = ViewportCamera {
            pan_x,
            pan_y,
            zoom: zoom.clamp(0.05, 64.0),
            rotation_rad,
        };
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativeSetFlipPreview(
    _env: JNIEnv,
    _class: JClass,
    flip_x: jboolean,
    flip_y: jboolean,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let mut p = runtime().preview.lock();
        p.flip_x = flip_x != JNI_FALSE;
        p.flip_y = flip_y != JNI_FALSE;
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativeRenderFrame(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let rt = runtime();
        let Some(mut r_guard) = rt.renderer.try_lock() else {
            return JNI_TRUE;
        };
        let Some(renderer) = r_guard.as_mut() else {
            return JNI_FALSE;
        };
        let camera = *rt.camera.lock();
        let preview = *rt.preview.lock();

        // Non-blocking try_lock on engine: if a background CPU job is running, still blit the cached GPU texture at 60 FPS!
        let doc_state = rt.engine.try_lock().and_then(|mut guard| {
            let (doc, disp_size) = guard.active_document_and_display_size()?;
            let sel_doc = guard.active_selection_document().unwrap_or_else(|| std::sync::Arc::clone(&doc));
            let (full, rect) = guard.take_dirty_state();
            let gpu_overlay = guard.gpu_stroke_overlay.clone();
            renderer.sync_impasto(&mut guard.impasto, doc.size.width, doc.size.height);
            Some((doc, sel_doc, disp_size, guard.render_generation, guard.selection_generation, full, rect, gpu_overlay))
        });

        let result = if let Some((doc, sel_doc, disp_size, render_gen, sel_gen, force_full, dirty_rect, gpu_overlay)) = doc_state {
            renderer.render_frame(&doc, &sel_doc, disp_size, render_gen, sel_gen, force_full, dirty_rect, camera, preview, gpu_overlay.as_ref())
        } else {
            renderer.present_cached_only(camera, preview)
        };

        match result {
            Ok(()) => JNI_TRUE,
            Err(e) => {
                set_gpu_error(format!("render_frame error: {e}"));
                JNI_FALSE
            }
        }
    }));

    match res {
        Ok(v) => v,
        Err(p) => {
            set_gpu_error(format!("Panic in nativeRenderFrame: {}", panic_payload_to_string(p)));
            JNI_FALSE
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kastamonushop_app_bridge_NativeSurfaceBridge_nativePresentCameraFrame(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let rt = runtime();
        let Some(mut r_guard) = rt.renderer.try_lock() else {
            return JNI_TRUE;
        };
        let Some(renderer) = r_guard.as_mut() else {
            return JNI_FALSE;
        };
        let camera = *rt.camera.lock();
        let preview = *rt.preview.lock();
        match renderer.present_cached_only(camera, preview) {
            Ok(()) => JNI_TRUE,
            Err(e) => {
                set_gpu_error(format!("present_camera_frame error: {e}"));
                JNI_FALSE
            }
        }
    }));

    match res {
        Ok(v) => v,
        Err(p) => {
            set_gpu_error(format!(
                "Panic in nativePresentCameraFrame: {}",
                panic_payload_to_string(p)
            ));
            JNI_FALSE
        }
    }
}

/// Updates the GPU blit shader's real-time color blindness proof mode (0=off, 1=protanopia, 2=deuteranopia).
pub fn set_color_blindness_mode(mode: u32) {
    let mut p = runtime().preview.lock();
    p.color_blindness_mode = mode;
}
