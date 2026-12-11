use super::KastamonuEngine;
use super::types::{AbrBrushSummary, AutoLevelsResult, CafSamplingStrokeInput, CameraRawPresetValues, DocumentInfo, EngineError, HistogramData, HistoryPanelData, LayerBounds, LayerBoundsEntry, LayerSummary, LayerThumbnail, LiquifyHistoryState, PuppetPinPoint, SampledColorInfo, SelectionBounds, SmartFilterItem, StrokeSample, TextLayerStyle, TextProExtras};

#[uniffi::export]
impl KastamonuEngine {
    pub fn new_document(&self, name: String, width: u32, height: u32) -> Result<DocumentInfo, EngineError> {
        self.new_document_impl(name, width, height)
    }

    pub fn open_document_bytes(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        self.open_document_bytes_impl(file_name, bytes)
    }

    /// Fast zero-reencode path for Android hardware-decoded RGBA8 bitmaps.
    /// Closes any previous document first so RAM never accumulates across opens.
    pub fn open_rgba_bytes(
        &self,
        file_name: String,
        width: u32,
        height: u32,
        rgba_bytes: Vec<u8>,
    ) -> Result<DocumentInfo, EngineError> {
        self.open_rgba_bytes_impl(file_name, width, height, rgba_bytes)
    }

    pub fn place_image_bytes(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        self.place_image_bytes_impl(file_name, bytes)
    }

    pub fn export_document_bytes(&self, format_ext: String) -> Result<Vec<u8>, EngineError> {
        self.export_document_bytes_impl(format_ext)
    }

    /// Creates a real PhotoCraft text layer using Android system fonts (`/system/fonts`).
    /// Converts desired pixel height `size_px` into exact document points via `doc.resolution_dpi`.
    /// Registers an in-memory TrueType/OpenType font (e.g. bundled APK studio fonts)
    /// into PhotoCraft's global text engine and returns the discovered font family names.
    pub fn register_font_bytes(&self, bytes: Vec<u8>) -> Vec<String> {
        self.register_font_bytes_impl(bytes)
    }

    /// Returns all available font family names (bundled studio fonts + Android system fonts).
    pub fn list_available_fonts(&self) -> Vec<String> {
        self.list_available_fonts_impl()
    }

    /// If the currently active layer is a PhotoCraft Text layer, returns its full typography properties
    /// so the Typography Studio opens in `type.edit` mode automatically.
    pub fn get_active_text_layer_style(&self) -> Option<TextLayerStyle> {
        self.get_active_text_layer_style_impl()
    }

    /// Creates a new PhotoCraft text layer (`type.create`) or edits an existing text layer in-place
    /// (`type.edit` + `type.setStyle`) + optional curved text warp (`type.warpText`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_or_edit_text_layer(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.add_or_edit_text_layer_impl(edit_layer_id, text, x, y, size_px, color_hex, align, font_family, bold, italic, underline, strikethrough, caps, h_scale, v_scale, tracking, line_height, vertical, warp_style, warp_bend, warp_h_dist, warp_v_dist)
    }

    /// Live 60 FPS proxy preview for Typography Studio (especially curved Text Warp `type.warpText`).
    /// Renders the exact PhotoCraft text + warp directly on the 512px proxy document so the user sees
    /// real-time bending, distortion, font, and alignment while dragging sliders.
    #[allow(clippy::too_many_arguments)]
    /// v2.2.0 Parça 1: Applies Text Pro non-destructive extras (Stroke, Drop Shadow, Outer Glow,
    /// Gradient Overlay, Opacity, Blend Mode, Rotation & optional Background Pill Box) to the active text layer.
    pub fn apply_text_pro_extras(
        &self,
        primary_color: String,
        extras: TextProExtras,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_text_pro_extras_impl(primary_color, extras)
    }

    pub fn update_proxy_text_preview(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_text_preview_impl(edit_layer_id, text, x, y, size_px, color_hex, align, font_family, bold, italic, underline, strikethrough, caps, h_scale, v_scale, tracking, line_height, vertical, warp_style, warp_bend, warp_h_dist, warp_v_dist)
    }

    /// v2.9.58 — Converts the active text layer between Point Text and Paragraph Text
    /// (`type.convertToParagraphText` / `type.convertToPointText`).
    pub fn convert_text_shape_pro(&self, to_paragraph: bool) -> Result<DocumentInfo, EngineError> {
        self.convert_text_shape_pro_impl(to_paragraph)
    }

    pub fn apply_text_kern_pair_pro(
        &self,
        caret_char: u32,
        delta_em_1000: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_text_kern_pair_pro_impl(caret_char, delta_em_1000)
    }

    pub fn update_proxy_text_pro_preview(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
        extras: TextProExtras,
    ) -> Result<(), EngineError> {
        self.update_proxy_text_pro_preview_impl(edit_layer_id, text, x, y, size_px, color_hex, align, font_family, bold, italic, underline, strikethrough, caps, h_scale, v_scale, tracking, line_height, vertical, warp_style, warp_bend, warp_h_dist, warp_v_dist, extras)
    }

    pub fn get_live_text_bounds_doc(&self) -> Option<LayerBounds> {
        self.get_live_text_bounds_doc_impl()
    }

    pub fn get_live_text_preview_thumb(&self) -> Option<LayerThumbnail> {
        self.get_live_text_preview_thumb_impl()
    }

    pub fn set_live_text_hidden_in_proxy(&self, hidden: bool) -> Result<(), EngineError> {
        self.set_live_text_hidden_in_proxy_impl(hidden)
    }

    /// Creates an anti-aliased glyph-shaped selection mask (`type.createSelection`) without leaving a text layer behind.
    #[allow(clippy::too_many_arguments)]
    pub fn create_text_selection_mask(
        &self,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.create_text_selection_mask_impl(text, x, y, size_px, align, font_family, bold, italic, caps, h_scale, v_scale, tracking, line_height, vertical, warp_style, warp_bend, warp_h_dist, warp_v_dist)
    }

    /// 60 FPS live proxy preview for PhotoCraft Puppet Warp (`edit.puppetWarp`).
    /// Scales pin coordinates into the 512px proxy space and warps target layer(s) smoothly.
    pub fn update_proxy_puppet_warp(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_puppet_warp_impl(pins, mode, density, expansion)
    }

    pub fn get_puppet_mesh_segments(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<Vec<f32>, EngineError> {
        self.get_puppet_mesh_segments_impl(pins, mode, density, expansion)
    }

    pub fn apply_puppet_warp(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_puppet_warp_impl(pins, mode, density, expansion)
    }

    pub fn resize_image(&self, width: u32, height: u32, resample: String) -> Result<DocumentInfo, EngineError> {
        self.resize_image_impl(width, height, resample)
    }

    /// Rasterizes the currently active Text layer into a normal editable pixel layer (`type.rasterize`).
    pub fn rasterize_active_text_layer(&self) -> Result<DocumentInfo, EngineError> {
        self.rasterize_active_text_layer_impl()
    }

    pub fn add_text_layer(
        &self,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.add_text_layer_impl(text, x, y, size_px, color_hex, align)
    }

    /// Applies a native PhotoCraft retouch stroke (`spot_heal`, `smudge`, `dodge`, `burn`)
    /// by automatically targeting the primary photo raster layer and restoring its lock afterward.
    pub fn apply_retouch_stroke(
        &self,
        tool: String,
        samples: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        strength: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_retouch_stroke_impl(tool, samples, size, hardness, strength)
    }

    pub fn sample_color_hex(&self, x: f32, y: f32) -> Result<String, EngineError> {
        self.sample_color_hex_impl(x, y)
    }

    pub fn set_symmetry(&self, mode: String) -> Result<(), EngineError> {
        self.set_symmetry_impl(mode)
    }

    /// Applies the net result of GPU-previewed flips and 90-degree rotations in one clean batch.
    pub fn apply_canvas_transform_batch(
        &self,
        quarter_turns_cw: i32,
        flip_h: bool,
        flip_v: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_canvas_transform_batch_impl(quarter_turns_cw, flip_h, flip_v)
    }

    /// Perspective Crop (`image.perspectiveCrop`): warps a 4-corner convex quad (TL, TR, BR, BL)
    /// into a flat upright rectangle in one undo step.
    pub fn perspective_crop(
        &self,
        tl_x: f32,
        tl_y: f32,
        tr_x: f32,
        tr_y: f32,
        br_x: f32,
        br_y: f32,
        bl_x: f32,
        bl_y: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.perspective_crop_impl(tl_x, tl_y, tr_x, tr_y, br_x, br_y, bl_x, bl_y)
    }

    pub fn crop_canvas(&self, x: i32, y: i32, width: i32, height: i32) -> Result<DocumentInfo, EngineError> {
        self.crop_canvas_impl(x, y, width, height)
    }

    /// Bakes the 60 FPS GPU-previewed Photo Mirror Effect into the photo raster layer once (single clean Undo step).
    /// `mode`: `"left_to_right"`, `"right_to_left"`, `"top_to_bottom"`, `"bottom_to_top"`.
    pub fn update_proxy_photo_mirror(&self, mode: String, axis_ratio: f32) -> Result<(), EngineError> {
        self.update_proxy_photo_mirror_impl(mode, axis_ratio)
    }

    pub fn apply_photo_mirror(&self, mode: String, axis_ratio: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_photo_mirror_impl(mode, axis_ratio)
    }

    /// Tiled upstream Gaussian Blur (`filter.blur.gaussian`) with transparency, lock & selection-mask parity.
    pub fn apply_blur_fast(&self, radius: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_blur_fast_impl(radius)
    }

    /// Tiled upstream Unsharp Mask sharpen (`filter.sharpen.unsharpMask`) with transparency, lock & selection parity.
    pub fn apply_sharpen_fast(&self, amount: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_sharpen_fast_impl(amount)
    }

    /// Starts a 60 FPS exact-parity alpha- & layer-preserving Proxy Preview (~512px) so EVERY PhotoCraft
    /// adjustment and filter preserves transparency, layers, and selection masks identically to `Uygula`.
    pub fn begin_proxy_preview(&self) -> Result<(), EngineError> {
        self.begin_proxy_preview_impl()
    }

    /// Resets the live proxy preview back to its clean untouched `base_doc` (used by Reset / Sıfırla).
    pub fn reset_proxy_preview(&self) -> Result<(), EngineError> {
        self.reset_proxy_preview_impl()
    }

    pub fn update_proxy_adjustment(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_adjustment_impl(kind, params_json)
    }

    pub fn update_proxy_blur(&self, radius: f32) -> Result<(), EngineError> {
        self.update_proxy_blur_impl(radius)
    }

    pub fn update_proxy_sharpen(&self, amount: f32) -> Result<(), EngineError> {
        self.update_proxy_sharpen_impl(amount)
    }

    /// Starts a 60 FPS multi-layer Proxy Preview (~512px WITHOUT flattening) so Layer Styles (`fx`)
    /// and future per-layer tools preview 100% live and identically to `Uygula` in 2-4ms.
    pub fn begin_layer_proxy_preview(&self) -> Result<(), EngineError> {
        self.begin_layer_proxy_preview_impl()
    }

    pub fn update_proxy_layer_effect(
        &self,
        kind: String,
        color_hex: String,
        size: f32,
        opacity: f32,
        distance: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_layer_effect_impl(kind, color_hex, size, opacity, distance)
    }

    /// v2.3.0 Parça 2: Fast 64-bin RGB + Luma histogram & clipping readout.
    /// Performance Rule #8/#9: Uses the <=1024px proxy when active, or stride-samples the document
    /// without ever allocating a full 50MP flatten buffer.
    pub fn get_active_histogram(&self) -> Result<HistogramData, EngineError> {
        self.get_active_histogram_impl()
    }

    /// v2.3.0 Parça 2: Ultra-fast (<0.05ms) 5x5 pixel neighborhood sampler at normalized (0..1) coordinates.
    /// Powers BOTH HSL Targeted Adjustment Tool (TAT) and Curves Black/Gray/White Eyedropper.
    pub fn sample_color_at_norm(&self, nx: f32, ny: f32) -> Result<SampledColorInfo, EngineError> {
        self.sample_color_at_norm_impl(nx, ny)
    }

    /// v2.3.0 Parça 2: Computes 0.5%/99.5% auto-levels black & white points per channel in <1ms.
    pub fn compute_auto_levels(&self) -> Result<AutoLevelsResult, EngineError> {
        self.compute_auto_levels_impl()
    }

    /// 60 FPS Proxy Preview for PhotoCraft's native Camera Raw develop pipeline
    /// (Exposure, Shadows, Highlights, Vibrance, Temperature, Tint, Clarity, Dehaze).
    pub fn update_proxy_camera_light(
        &self,
        exposure: f32,
        shadows: f32,
        highlights: f32,
        vibrance: f32,
        temperature: f32,
        tint: f32,
        clarity: f32,
        dehaze: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_camera_light_impl(exposure, shadows, highlights, vibrance, temperature, tint, clarity, dehaze)
    }

    /// Commits PhotoCraft's native Camera Raw develop pipeline once on the active photo layer.
    pub fn apply_camera_light(
        &self,
        exposure: f32,
        shadows: f32,
        highlights: f32,
        vibrance: f32,
        temperature: f32,
        tint: f32,
        clarity: f32,
        dehaze: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_camera_light_impl(exposure, shadows, highlights, vibrance, temperature, tint, clarity, dehaze)
    }

    /// 60 FPS Live Proxy Preview for non-destructive Gradient Fill (`gradient.fill.create`).
    pub fn update_proxy_gradient(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        start_hex: String,
        end_hex: String,
        opacity: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_gradient_impl(from_x, from_y, to_x, to_y, style, start_hex, end_hex, opacity)
    }

    /// Commits a real non-destructive Gradient Fill layer (`gradient.fill.create`), masked by any active selection.
    pub fn apply_gradient_fill(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        start_hex: String,
        end_hex: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_gradient_fill_impl(from_x, from_y, to_x, to_y, style, start_hex, end_hex, opacity)
    }

    /// 60 FPS Live Proxy Preview for Vector Shapes (`shape.create`).
    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_shape(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
        rotation_deg: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_shape_impl(kind, x0, y0, x1, y1, fill_hex, stroke_hex, stroke_width, corner_radius, sides, rotation_deg)
    }

    /// Commits a native Vector Shape layer (`shape.create`) — movable, scalable, rotatable & compatible with Layer FX.
    #[allow(clippy::too_many_arguments)]
    pub fn create_shape_layer(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
        rotation_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.create_shape_layer_impl(kind, x0, y0, x1, y1, fill_hex, stroke_hex, stroke_width, corner_radius, sides, rotation_deg)
    }

    /// Starts a 60 FPS incremental dirty-rect Liquify session using PhotoCraft's native
    /// `LiquifyField` + `ProxyImage` (640px proxy, <1ms per finger move).
    pub fn begin_liquify_session(&self) -> Result<(), EngineError> {
        self.begin_liquify_session_impl()
    }

    pub fn liquify_stroke_begin(
        &self,
        tool: String,
        size: f32,
        pressure: f32,
        density: f32,
        x: f32,
        y: f32,
    ) -> Result<(), EngineError> {
        self.liquify_stroke_begin_impl(tool, size, pressure, density, x, y)
    }

    pub fn liquify_stroke_move(&self, x: f32, y: f32) -> Result<(), EngineError> {
        self.liquify_stroke_move_impl(x, y)
    }

    pub fn liquify_stroke_end(&self) {
        self.liquify_stroke_end_impl()
    }

    pub fn liquify_stroke_begin_pro(
        &self,
        tool: String,
        size: f32,
        pressure: f32,
        density: f32,
        rate: f32,
        x: f32,
        y: f32,
    ) -> Result<(), EngineError> {
        self.liquify_stroke_begin_pro_impl(tool, size, pressure, density, rate, x, y)
    }

    pub fn set_liquify_pin_edges(&self, pin: bool) {
        self.set_liquify_pin_edges_impl(pin)
    }

    pub fn liquify_mask_action(&self, action: String) -> Result<LiquifyHistoryState, EngineError> {
        self.liquify_mask_action_impl(action)
    }

    pub fn liquify_reconstruct_all(&self, amount_pct: f32) -> Result<LiquifyHistoryState, EngineError> {
        self.liquify_reconstruct_all_impl(amount_pct)
    }

    pub fn liquify_lasso_mask(&self, points: Vec<StrokeSample>, freeze: bool) -> Result<LiquifyHistoryState, EngineError> {
        self.liquify_lasso_mask_impl(points, freeze)
    }

    pub fn reset_liquify_session(&self) -> Result<(), EngineError> {
        self.reset_liquify_session_impl()
    }

    /// Commits the Liquify displacement field ONCE at full resolution using PhotoCraft's
    /// Catmull-Rom bicubic `apply_liquify` (premultiplied alpha, parallel tile-by-tile, undoable).
    pub fn commit_liquify_session(&self) -> Result<DocumentInfo, EngineError> {
        self.commit_liquify_session_impl()
    }

    pub fn liquify_undo(&self) -> Result<LiquifyHistoryState, EngineError> {
        self.liquify_undo_impl()
    }

    pub fn liquify_redo(&self) -> Result<LiquifyHistoryState, EngineError> {
        self.liquify_redo_impl()
    }

    pub fn get_liquify_history_state(&self) -> LiquifyHistoryState {
        self.get_liquify_history_state_impl()
    }

    /// Ultra-fast (<0.3ms) live Floating Loupe / Magnifier pixel sampler around `(doc_x, doc_y)`.
    /// Composites all visible raster layers (including in-progress live strokes!) onto a tiny
    /// `out_size x out_size` RGBA8 buffer with crisp checkerboard transparency.
    pub fn sample_loupe_patch(
        &self,
        doc_x: f32,
        doc_y: f32,
        half_extent_px: f32,
        out_size: u32,
    ) -> Option<LayerThumbnail> {
        self.sample_loupe_patch_impl(doc_x, doc_y, half_extent_px, out_size)
    }

    pub fn cancel_liquify_session(&self) {
        self.cancel_liquify_session_impl()
    }

    /// One-tap Smart Auto Enhance using PhotoCraft's native `image.autoTone`, `image.autoColor`, or `image.autoContrast`.
    pub fn apply_auto_enhance(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        self.apply_auto_enhance_impl(mode)
    }

    /// 60 FPS Live Proxy Preview for Cinematic Looks + Vignette + Film Grain (`filter.cameraRaw`).
    pub fn update_proxy_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_cinema_look_impl(preset, intensity, vignette, grain)
    }

    /// Commits Cinematic Look + Vignette + Film Grain once at full resolution.
    pub fn apply_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_cinema_look_impl(preset, intensity, vignette, grain)
    }

    /// 60 FPS Live Proxy Preview for Motion Blur (`filter.blur.motionBlur`).
    pub fn update_proxy_motion_blur(&self, angle: f32, distance: f32) -> Result<(), EngineError> {
        self.update_proxy_motion_blur_impl(angle, distance)
    }

    /// Commits Motion Blur (`filter.blur.motionBlur`) at full resolution.
    pub fn apply_motion_blur(&self, angle: f32, distance: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_motion_blur_impl(angle, distance)
    }

    /// 60 FPS Live Proxy Preview for Radial Blur (`filter.blur.radialBlur`, zoom or spin).
    pub fn update_proxy_radial_blur(&self, amount: f32, method: String) -> Result<(), EngineError> {
        self.update_proxy_radial_blur_impl(amount, method)
    }

    /// Commits Radial Blur (`filter.blur.radialBlur`) at full resolution.
    pub fn apply_radial_blur(&self, amount: f32, method: String) -> Result<DocumentInfo, EngineError> {
        self.apply_radial_blur_impl(amount, method)
    }

    /// One-tap Smart Action: Automatically selects the main subject, inverts, and erases the background to transparency.
    pub fn smart_remove_background(&self) -> Result<DocumentInfo, EngineError> {
        self.smart_remove_background_impl()
    }

    /// One-tap Smart Action: Automatically selects the main subject and blurs ONLY the background (Portrait Bokeh).
    pub fn smart_portrait_blur(&self, radius: f32) -> Result<DocumentInfo, EngineError> {
        self.smart_portrait_blur_impl(radius)
    }

    /// Generates 7 live mini-preview thumbnails of the user's ACTUAL open photo for the Cinema Looks strip.
    pub fn render_cinema_look_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        self.render_cinema_look_thumbs_impl(thumb_size)
    }

    /// 60 FPS Live Proxy Preview for 8-Channel HSL Color Mixer (O(1) RAM, exact 1:1 parity with Uygula).
    pub fn update_proxy_hsl_mixer(
        &self,
        hsl_hue: Vec<f32>,
        hsl_sat: Vec<f32>,
        hsl_lum: Vec<f32>,
    ) -> Result<(), EngineError> {
        self.update_proxy_hsl_mixer_impl(hsl_hue, hsl_sat, hsl_lum)
    }

    /// Commits 8-Channel HSL Color Mixer once at full resolution (zero working-memory error even on 50MP photos).
    pub fn apply_hsl_mixer(
        &self,
        hsl_hue: Vec<f32>,
        hsl_sat: Vec<f32>,
        hsl_lum: Vec<f32>,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_hsl_mixer_impl(hsl_hue, hsl_sat, hsl_lum)
    }

    /// Native Paint Bucket (`paint.bucket`) flood-fill at `(x, y)` with tolerance & contiguous option.
    pub fn apply_paint_bucket(
        &self,
        x: i32,
        y: i32,
        color_hex: String,
        tolerance: u32,
        contiguous: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_paint_bucket_impl(x, y, color_hex, tolerance, contiguous)
    }

    /// Generates 10 live mini-preview thumbnails of the user's ACTUAL open photo for the Filter Gallery
    /// (`none` + 9 Artistic & Pixelate filters).
    pub fn render_filter_gallery_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        self.render_filter_gallery_thumbs_impl(thumb_size)
    }

    /// 60 FPS Live Proxy Preview for Filter Gallery (Artistic & Pixelate).
    pub fn update_proxy_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<(), EngineError> {
        self.update_proxy_gallery_filter_impl(kind, amount, detail)
    }

    /// Commits a Filter Gallery effect once at full resolution (undoable).
    pub fn apply_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_gallery_filter_impl(kind, amount, detail)
    }

    /// Renders 6 live mini photo thumbnails (`Orijinal` + 5 Light & Distort effects) on the active document.
    pub fn render_light_distort_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        self.render_light_distort_thumbs_impl(thumb_size)
    }

    /// 60 FPS live proxy preview for Light & Distort effects (`lensFlare`, `lensBlur`, `wave`, `spherize`, `twirl`).
    pub fn update_proxy_light_distort(
        &self,
        kind: String,
        amount: f32,
        detail: f32,
        param_x: f32,
        param_y: f32,
        variant: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_light_distort_impl(kind, amount, detail, param_x, param_y, variant)
    }

    /// Commits a Light & Distort effect once at full resolution (undoable).
    pub fn apply_light_distort(
        &self,
        kind: String,
        amount: f32,
        detail: f32,
        param_x: f32,
        param_y: f32,
        variant: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_light_distort_impl(kind, amount, detail, param_x, param_y, variant)
    }

    pub fn end_proxy_preview(&self) {
        self.end_proxy_preview_impl()
    }

    pub fn get_active_layer_bounds(&self) -> Option<SelectionBounds> {
        self.get_active_layer_bounds_impl()
    }

    /// Returns bounds for all visible non-group layers for direct manipulation & Smart Guides.
    /// Sets the live proxy preview max dimension (Yüksek 1280, Orta 768, Düşük 512, Patates 320).
    /// Renders a tiny (e.g. 88px) live thumbnail of the active document with a PhotoCraft filter command applied.
    pub fn render_filter_pro_thumbnail(
        &self,
        cmd_id: String,
        params_json: String,
        max_dim: u32,
    ) -> Result<LayerThumbnail, EngineError> {
        self.render_filter_pro_thumbnail_impl(cmd_id, params_json, max_dim)
    }

    /// Sets the document undo/history depth (35..200) and proportional history memory budget.
    /// One-tap offline Remove Background (`layer.removeBackground`) creating a non-destructive layer mask.
    pub fn remove_background_pro(
        &self,
        refine: bool,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.remove_background_pro_impl(refine, sample_all_layers)
    }

    /// 4-corner Perspective Crop (`image.perspectiveCrop`) rectifying a skewed quad onto an upright canvas.
    pub fn apply_perspective_crop_pro(
        &self,
        corners_json: String,
        width: Option<u32>,
        height: Option<u32>,
        interpolation: String,
        flatten_unsupported: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_perspective_crop_pro_impl(corners_json, width, height, interpolation, flatten_unsupported)
    }

    /// 3D Vanishing Point (`filter.vanishingPoint`) supporting perspective planes, tear-off planes, layer paste & 3D clone.
    /// Live proxy preview for 3D Vanishing Point (`filter.vanishingPoint`), scaling corners & clone coords into proxy space.
    pub fn update_proxy_vanishing_point(&self, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_vanishing_point_impl(params_json)
    }

    pub fn apply_vanishing_point_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_vanishing_point_pro_impl(params_json)
    }

    /// Panorama Stitching (`file.automate.photomerge`) — commits stitched panorama as an Undoable step.
    pub fn photomerge_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.photomerge_pro_impl(params_json)
    }

    /// Merge to HDR Pro (`file.automate.mergeToHdrPro`) — commits merged HDR as an Undoable step.
    pub fn merge_to_hdr_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.merge_to_hdr_pro_impl(params_json)
    }

    /// Crop & Straighten Photos (`file.automate.cropAndStraightenPhotos`) — commits result as an Undoable step.
    pub fn crop_and_straighten_pro(&self) -> Result<u32, EngineError> {
        self.crop_and_straighten_pro_impl()
    }

    /// Full Painting Symmetry Pro: vertical, horizontal, dual, diagonal (with movable center & rotation) + radial & mandala (2..16 arms).
    pub fn set_symmetry_pro(
        &self,
        mode: String,
        center_x: f32,
        center_y: f32,
        rotation_deg: f32,
        segments: u32,
    ) -> Result<String, EngineError> {
        self.set_symmetry_pro_impl(mode, center_x, center_y, rotation_deg, segments)
    }

    /// Symmetry from Path (`paint.symmetryFromPath`): mirrors brush/pencil/eraser strokes across a Bezier work or layer path.
    pub fn set_symmetry_from_path(&self, path_name: String) -> Result<u32, EngineError> {
        self.set_symmetry_from_path_impl(path_name)
    }

    pub fn update_proxy_mesh_warp_pro(&self, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_mesh_warp_pro_impl(params_json)
    }

    pub fn apply_mesh_warp_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_mesh_warp_pro_impl(params_json)
    }

    pub fn update_proxy_free_distort_pro(&self, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_free_distort_pro_impl(params_json)
    }

    pub fn apply_free_distort_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_free_distort_pro_impl(params_json)
    }

    pub fn active_layer_has_transparency(&self) -> bool {
        self.active_layer_has_transparency_impl()
    }

    pub fn update_proxy_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_color_to_alpha_pro_impl(color_hex, trans_thresh, opac_thresh)
    }

    pub fn apply_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_color_to_alpha_pro_impl(color_hex, trans_thresh, opac_thresh)
    }

    pub fn update_proxy_cast_shadow_pro(
        &self,
        angle_deg: f32,
        length_pct: f32,
        blur_px: f32,
        opacity: f32,
        offset_y_px: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_cast_shadow_pro_impl(angle_deg, length_pct, blur_px, opacity, offset_y_px)
    }

    pub fn apply_cast_shadow_pro(
        &self,
        angle_deg: f32,
        length_pct: f32,
        blur_px: f32,
        opacity: f32,
        offset_y_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_cast_shadow_pro_impl(angle_deg, length_pct, blur_px, opacity, offset_y_px)
    }

    pub fn update_proxy_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<(), EngineError> {
        self.update_proxy_light_wrap_pro_impl(radius_px, strength)
    }

    pub fn apply_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_light_wrap_pro_impl(radius_px, strength)
    }

    pub fn update_proxy_local_light_mask_pro(
        &self,
        mode: String,
        x0_norm: f32,
        y0_norm: f32,
        x1_norm: f32,
        y1_norm: f32,
        feather: f32,
        invert: bool,
        exposure: f32,
        contrast: f32,
        warmth: f32,
        saturation: f32,
        clarity: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_local_light_mask_pro_impl(mode, x0_norm, y0_norm, x1_norm, y1_norm, feather, invert, exposure, contrast, warmth, saturation, clarity)
    }

    pub fn apply_local_light_mask_pro(
        &self,
        mode: String,
        x0_norm: f32,
        y0_norm: f32,
        x1_norm: f32,
        y1_norm: f32,
        feather: f32,
        invert: bool,
        exposure: f32,
        contrast: f32,
        warmth: f32,
        saturation: f32,
        clarity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_local_light_mask_pro_impl(mode, x0_norm, y0_norm, x1_norm, y1_norm, feather, invert, exposure, contrast, warmth, saturation, clarity)
    }

    pub fn update_proxy_frequency_separation_pro(
        &self,
        radius_px: f32,
        preview_mode: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_frequency_separation_pro_impl(radius_px, preview_mode)
    }

    pub fn apply_frequency_separation_pro(
        &self,
        radius_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_frequency_separation_pro_impl(radius_px)
    }

    pub fn list_patterns_json(&self) -> Result<String, EngineError> {
        self.list_patterns_json_impl()
    }

    pub fn define_pattern_pro(&self, name: String) -> Result<String, EngineError> {
        self.define_pattern_pro_impl(name)
    }

    pub fn delete_pattern_pro(&self, pattern_id: String) -> Result<String, EngineError> {
        self.delete_pattern_pro_impl(pattern_id)
    }

    pub fn update_proxy_pattern_fill_pro(
        &self,
        pattern_id: String,
        scale_pct: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_pattern_fill_pro_impl(pattern_id, scale_pct, angle_deg, phase_x, phase_y, opacity)
    }

    pub fn apply_pattern_fill_pro(
        &self,
        pattern_id: String,
        scale_pct: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_pattern_fill_pro_impl(pattern_id, scale_pct, angle_deg, phase_x, phase_y, opacity)
    }

    pub fn timeline_info_json(&self) -> Result<String, EngineError> {
        self.timeline_info_json_impl()
    }

    pub fn timeline_create_pro(&self, duration: u32, fps: f32) -> Result<String, EngineError> {
        self.timeline_create_pro_impl(duration, fps)
    }

    pub fn timeline_set_props_pro(&self, duration: u32, fps: f32) -> Result<String, EngineError> {
        self.timeline_set_props_pro_impl(duration, fps)
    }

    pub fn timeline_restore_layer_visibilities_pro(
        &self,
        visible_layer_ids: Vec<u64>,
        show_all: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.timeline_restore_layer_visibilities_pro_impl(visible_layer_ids, show_all)
    }

    pub fn timeline_delete_pro(&self) -> Result<String, EngineError> {
        self.timeline_delete_pro_impl()
    }

    pub fn timeline_set_frame_pro(
        &self,
        frame: u32,
        sync_layer_visibility: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.timeline_set_frame_pro_impl(frame, sync_layer_visibility)
    }

    pub fn timeline_add_frame_layer_pro(&self, duplicate_current: bool) -> Result<DocumentInfo, EngineError> {
        self.timeline_add_frame_layer_pro_impl(duplicate_current)
    }

    pub fn export_animated_gif_bytes(
        &self,
        fps: f32,
        max_dim: u32,
        loop_forever: bool,
        use_layers_as_frames: bool,
    ) -> Result<Vec<u8>, EngineError> {
        self.export_animated_gif_bytes_impl(fps, max_dim, loop_forever, use_layers_as_frames)
    }

    pub fn artboard_new_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.artboard_new_pro_impl(name, width, height, bg_mode)
    }

    pub fn artboard_add_beside_pro(
        &self,
        side: String,
        duplicate: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.artboard_add_beside_pro_impl(side, duplicate)
    }

    pub fn artboard_from_layers_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
        self.artboard_from_layers_pro_impl(name)
    }

    pub fn export_artboards_pdf_bytes(
        &self,
        include_bg: bool,
        include_name: bool,
    ) -> Result<Vec<u8>, EngineError> {
        self.export_artboards_pdf_bytes_impl(include_bg, include_name)
    }

    pub fn slice_list_json(&self) -> Result<String, EngineError> {
        self.slice_list_json_impl()
    }

    pub fn slice_action_pro(
        &self,
        action: String,
        rows: u32,
        cols: u32,
    ) -> Result<String, EngineError> {
        self.slice_action_pro_impl(action, rows, cols)
    }

    pub fn type_opentype_toggle_pro(
        &self,
        feature: String,
        enabled: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.type_opentype_toggle_pro_impl(feature, enabled)
    }

    pub fn set_text_numerals_pro(&self, style: String) -> Result<DocumentInfo, EngineError> {
        self.set_text_numerals_pro_impl(style)
    }

    pub fn list_text_styles_json(&self, paragraph: bool) -> Result<String, EngineError> {
        self.list_text_styles_json_impl(paragraph)
    }

    pub fn create_text_style_pro(&self, paragraph: bool, name: String) -> Result<String, EngineError> {
        self.create_text_style_pro_impl(paragraph, name)
    }

    pub fn apply_text_style_pro(&self, paragraph: bool, style_id: u32) -> Result<DocumentInfo, EngineError> {
        self.apply_text_style_pro_impl(paragraph, style_id)
    }

    pub fn delete_text_style_pro(&self, paragraph: bool, style_id: u32) -> Result<String, EngineError> {
        self.delete_text_style_pro_impl(paragraph, style_id)
    }

    pub fn save_or_load_default_type_styles_pro(&self, save: bool) -> Result<DocumentInfo, EngineError> {
        self.save_or_load_default_type_styles_pro_impl(save)
    }

    pub fn hit_test_text_pro(&self, doc_x: f32, doc_y: f32) -> Result<String, EngineError> {
        self.hit_test_text_pro_impl(doc_x, doc_y)
    }

    pub fn paste_lorem_ipsum_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.paste_lorem_ipsum_pro_impl()
    }

    pub fn replace_all_missing_fonts_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.replace_all_missing_fonts_pro_impl()
    }

    pub fn update_all_text_layers_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.update_all_text_layers_pro_impl()
    }

    pub fn type_orientation_pro(&self, vertical: bool) -> Result<DocumentInfo, EngineError> {
        self.type_orientation_pro_impl(vertical)
    }

    pub fn type_path_or_convert_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
        self.type_path_or_convert_pro_impl(action)
    }

    pub fn set_text_path_placement_pro(
        &self,
        start_px: f32,
        end_px: Option<f32>,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.set_text_path_placement_pro_impl(start_px, end_px, flip)
    }

    pub fn fill_text_in_path_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.fill_text_in_path_pro_impl()
    }

    pub fn attach_text_to_circle_path_pro(
        &self,
        radius_norm: f32,
        start_px: f32,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.attach_text_to_circle_path_pro_impl(radius_norm, start_px, flip)
    }

    pub fn vector_active_path_json(&self) -> Result<String, EngineError> {
        self.vector_active_path_json_impl()
    }

    pub fn vector_move_anchor_pro(
        &self,
        subpath: u32,
        knot: u32,
        dx: f64,
        dy: f64,
    ) -> Result<DocumentInfo, EngineError> {
        self.vector_move_anchor_pro_impl(subpath, knot, dx, dy)
    }

    pub fn vector_move_handle_pro(
        &self,
        subpath: u32,
        knot: u32,
        handle: String,
        to_x: f64,
        to_y: f64,
        independent: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.vector_move_handle_pro_impl(subpath, knot, handle, to_x, to_y, independent)
    }

    pub fn vector_convert_point_pro(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        self.vector_convert_point_pro_impl(subpath, knot)
    }

    pub fn vector_add_anchor_pro(&self, subpath: u32, knot: u32, t: f64) -> Result<DocumentInfo, EngineError> {
        self.vector_add_anchor_pro_impl(subpath, knot, t)
    }

    pub fn vector_delete_anchor_pro(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        self.vector_delete_anchor_pro_impl(subpath, knot)
    }

    pub fn vector_path_selection_pro(&self, op: String) -> Result<DocumentInfo, EngineError> {
        self.vector_path_selection_pro_impl(op)
    }

    pub fn apply_offset_path_pro(&self, offset_px: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_offset_path_pro_impl(offset_px)
    }

    pub fn update_proxy_radial_array_pro(
        &self,
        count: u32,
        radius_px: f32,
        start_angle_deg: f32,
        rotate_copies: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_radial_array_pro_impl(count, radius_px, start_angle_deg, rotate_copies)
    }

    pub fn apply_radial_array_pro(
        &self,
        count: u32,
        radius_px: f32,
        start_angle_deg: f32,
        rotate_copies: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_radial_array_pro_impl(count, radius_px, start_angle_deg, rotate_copies)
    }

    pub fn export_document_svg_bytes(&self) -> Result<Vec<u8>, EngineError> {
        self.export_document_svg_bytes_impl()
    }

    pub fn place_image_into_frame_pro(
        &self,
        rgba_bytes: Vec<u8>,
        img_w: u32,
        img_h: u32,
        rect_x: i32,
        rect_y: i32,
        rect_w: i32,
        rect_h: i32,
        shape: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.place_image_into_frame_pro_impl(rgba_bytes, img_w, img_h, rect_x, rect_y, rect_w, rect_h, shape)
    }

    pub fn update_proxy_tilt_iris_pro(
        &self,
        mode: String,
        cx: f32,
        cy: f32,
        radius_x: f32,
        radius_y: f32,
        angle_deg: f32,
        blur_px: f32,
        feather: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_tilt_iris_pro_impl(mode, cx, cy, radius_x, radius_y, angle_deg, blur_px, feather)
    }

    pub fn apply_tilt_iris_pro(
        &self,
        mode: String,
        cx: f32,
        cy: f32,
        radius_x: f32,
        radius_y: f32,
        angle_deg: f32,
        blur_px: f32,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_tilt_iris_pro_impl(mode, cx, cy, radius_x, radius_y, angle_deg, blur_px, feather)
    }

    pub fn set_history_limit(&self, max_states: u32) {
        self.set_history_limit_impl(max_states)
    }

    /// Extracts dominant HEX colors (#RRGGBB) from the active document via fast k-means quantization.
    pub fn extract_dominant_palette(&self, count: u32) -> Result<Vec<String>, EngineError> {
        self.extract_dominant_palette_impl(count)
    }

    /// Executes a Pen/Bezier vector path action: "select", "stroke", or "fill".
    pub fn apply_bezier_path_pro(
        &self,
        points_json: String,
        closed: bool,
        action: String,
        stroke_width: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_bezier_path_pro_impl(points_json, closed, action, stroke_width, color_hex)
    }

    /// Runs a single Macro/Recipe PhotoCraft command step on the active document.
    pub fn run_macro_step(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.run_macro_step_impl(cmd_id, params_json)
    }

    pub fn set_proxy_quality(&self, max_dim: u32) {
        self.set_proxy_quality_impl(max_dim)
    }

    pub fn get_all_layer_bounds(&self) -> Vec<LayerBoundsEntry> {
        self.get_all_layer_bounds_impl()
    }

    /// Hit-tests visible layers from top to bottom at document pixel `(doc_x, doc_y)`.
    /// Skips fully transparent pixels on raster layers (with a small 6px touch tolerance for thin strokes)
    /// and returns the topmost matching layer ID, or `None` if tapping empty space.
    pub fn hit_test_layer_at(&self, doc_x: f32, doc_y: f32) -> Option<u64> {
        self.hit_test_layer_at_impl(doc_x, doc_y)
    }

    /// Temporarily hides a layer in the GPU composite while dragging its floating preview (zero undo steps).
    pub fn set_transform_hidden_layer(&self, layer_id: Option<u64>) {
        self.set_transform_hidden_layer_impl(layer_id)
    }

    /// Independently moves, scales (%), and rotates (deg) ONLY the currently active layer (`edit.transform`).
    pub fn transform_active_layer(
        &self,
        dx: f32,
        dy: f32,
        scale_pct: f32,
        rotate_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.transform_active_layer_impl(dx, dy, scale_pct, rotate_deg)
    }

    /// Independently moves, stretches (scaleX%, scaleY%), and rotates (deg) the active layer in 1 clean Undo step.
    pub fn transform_active_layer_xy(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.transform_active_layer_xy_impl(dx, dy, scale_x_pct, scale_y_pct, rotate_deg)
    }

    /// Creates a single native PhotoCraft adjustment layer with final slider values (called once on Uygula after 60 FPS GPU preview).
    pub fn apply_adjustment_once(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_adjustment_once_impl(kind, params_json)
    }

    pub fn begin_live_adjustment(&self, kind: String, params_json: String) -> Result<u64, EngineError> {
        self.begin_live_adjustment_impl(kind, params_json)
    }

    pub fn update_live_adjustment(&self, layer_id: u64, params_json: String) -> Result<(), EngineError> {
        self.update_live_adjustment_impl(layer_id, params_json)
    }

    pub fn commit_live_adjustment(&self) -> Result<(), EngineError> {
        self.commit_live_adjustment_impl()
    }

    pub fn cancel_live_adjustment(&self) -> Result<(), EngineError> {
        self.cancel_live_adjustment_impl()
    }

    pub fn delete_layer_by_id(&self, layer_id: u64) -> Result<(), EngineError> {
        self.delete_layer_by_id_impl(layer_id)
    }

    pub fn begin_live_filter(&self) -> Result<(), EngineError> {
        self.begin_live_filter_impl()
    }

    pub fn update_live_filter(&self, command_id: String, params_json: String) -> Result<(), EngineError> {
        self.update_live_filter_impl(command_id, params_json)
    }

    pub fn commit_live_filter(&self) -> Result<(), EngineError> {
        self.commit_live_filter_impl()
    }

    pub fn cancel_live_filter(&self) -> Result<(), EngineError> {
        self.cancel_live_filter_impl()
    }

    pub fn undo(&self) -> Result<DocumentInfo, EngineError> {
        self.undo_impl()
    }

    pub fn redo(&self) -> Result<DocumentInfo, EngineError> {
        self.redo_impl()
    }

    pub fn get_document_info(&self) -> Result<DocumentInfo, EngineError> {
        self.get_document_info_impl()
    }

    pub fn get_layers(&self) -> Result<Vec<LayerSummary>, EngineError> {
        self.get_layers_impl()
    }

    /// Generates a lightweight RGBA8 mini-thumbnail (<= max_dim px) for a single layer
    /// so the user can visually see what is painted on each layer in the Layers panel.
    /// Renders ONLY the layer's tight `content_bounds` (zero canvas letterboxing) for 1:1 Free Transform preview.
    pub fn get_layer_bounds_preview(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        self.get_layer_bounds_preview_impl(layer_id, max_dim)
    }

    pub fn get_layer_thumbnail(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        self.get_layer_thumbnail_impl(layer_id, max_dim)
    }

    /// Instant Before/After compare mode: hides all layers except the original Background (zero undo steps).
    pub fn set_compare_original(&self, enabled: bool) {
        self.set_compare_original_impl(enabled)
    }

    pub fn move_layer_up(&self) -> Result<Vec<LayerSummary>, EngineError> {
        self.move_layer_up_impl()
    }

    pub fn move_layer_down(&self) -> Result<Vec<LayerSummary>, EngineError> {
        self.move_layer_down_impl()
    }

    pub fn duplicate_active_layer(&self) -> Result<Vec<LayerSummary>, EngineError> {
        self.duplicate_active_layer_impl()
    }

    pub fn merge_layer_down(&self) -> Result<Vec<LayerSummary>, EngineError> {
        self.merge_layer_down_impl()
    }

    /// Copies the active selection onto a brand-new independent layer (`layer.new.layerViaCopy`)
    /// so it can immediately be moved, scaled, rotated, or styled with `fx`!
    pub fn layer_via_copy(&self) -> Result<DocumentInfo, EngineError> {
        self.layer_via_copy_impl()
    }

    /// Softens active selection edges (`select.modify.feather`) for seamless cutouts and masks.
    pub fn feather_selection(&self, radius: f32) -> Result<Option<SelectionBounds>, EngineError> {
        self.feather_selection_impl(radius)
    }

    /// Applies a non-destructive PhotoCraft Layer Style (`dropShadow`, `stroke`, `outerGlow`, `colorOverlay`).
    pub fn apply_layer_effect(
        &self,
        kind: String,
        color_hex: String,
        size: f32,
        opacity: f32,
        distance: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_layer_effect_impl(kind, color_hex, size, opacity, distance)
    }

    pub fn clear_layer_effects(&self) -> Result<DocumentInfo, EngineError> {
        self.clear_layer_effects_impl()
    }

    pub fn set_mask_paint_mode(&self, enabled: bool) {
        self.set_mask_paint_mode_impl(enabled)
    }

    pub fn add_layer_mask(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        self.add_layer_mask_impl(mode)
    }

    pub fn toggle_layer_mask_enabled(&self, layer_id: u64, enabled: bool) -> Result<DocumentInfo, EngineError> {
        self.toggle_layer_mask_enabled_impl(layer_id, enabled)
    }

    pub fn invert_active_layer_mask(&self) -> Result<DocumentInfo, EngineError> {
        self.invert_active_layer_mask_impl()
    }

    pub fn delete_active_layer_mask(&self) -> Result<DocumentInfo, EngineError> {
        self.delete_active_layer_mask_impl()
    }

    pub fn apply_active_layer_mask(&self) -> Result<DocumentInfo, EngineError> {
        self.apply_active_layer_mask_impl()
    }

    pub fn toggle_clipping_mask(&self) -> Result<DocumentInfo, EngineError> {
        self.toggle_clipping_mask_impl()
    }

    pub fn group_active_layer(&self, name: String) -> Result<DocumentInfo, EngineError> {
        self.group_active_layer_impl(name)
    }

    pub fn ungroup_active_layer(&self) -> Result<DocumentInfo, EngineError> {
        self.ungroup_active_layer_impl()
    }

    pub fn update_proxy_blend_if(
        &self,
        this_black: u8,
        this_white: u8,
        under_black: u8,
        under_white: u8,
        feather: u8,
    ) -> Result<(), EngineError> {
        self.update_proxy_blend_if_impl(this_black, this_white, under_black, under_white, feather)
    }

    pub fn apply_blend_if(
        &self,
        this_black: u8,
        this_white: u8,
        under_black: u8,
        under_white: u8,
        feather: u8,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_blend_if_impl(this_black, this_white, under_black, under_white, feather)
    }

    pub fn reset_blend_if(&self) -> Result<DocumentInfo, EngineError> {
        self.reset_blend_if_impl()
    }

    /// Live 60 FPS proxy preview for full Camera RAW Pro JSON parameters (Basic, Detail, 3-Way Color Grading, Calibration, Vignette/Grain).
    pub fn update_proxy_camera_raw_json(&self, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_camera_raw_json_impl(params_json)
    }

    /// Commits full Camera RAW Pro JSON parameters to the active layer in 1 clean Undo step.
    pub fn apply_camera_raw_json(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_camera_raw_json_impl(params_json)
    }

    /// Parses a real Adobe Lightroom / Camera Raw `.xmp` preset file directly into slider values.
    pub fn parse_xmp_preset_bytes(&self, bytes: Vec<u8>) -> Result<CameraRawPresetValues, EngineError> {
        self.parse_xmp_preset_bytes_impl(bytes)
    }

    /// Live 60 FPS proxy preview for Lens Correction (`filter.lensCorrection`).
    pub fn update_proxy_lens_correction(
        &self,
        distortion: f32,
        vignette_amount: f32,
        red_cyan: f32,
        blue_yellow: f32,
        vertical: f32,
        horizontal: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_lens_correction_impl(distortion, vignette_amount, red_cyan, blue_yellow, vertical, horizontal)
    }

    /// Commits Lens Correction (`filter.lensCorrection`) in 1 clean Undo step.
    pub fn apply_lens_correction(
        &self,
        distortion: f32,
        vignette_amount: f32,
        red_cyan: f32,
        blue_yellow: f32,
        vertical: f32,
        horizontal: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_lens_correction_impl(distortion, vignette_amount, red_cyan, blue_yellow, vertical, horizontal)
    }

    /// Live 60 FPS proxy preview for imported `.cube` / `.3dl` / `.look` 3D LUT file.
    pub fn update_proxy_color_lookup(&self, file_name: String, lut_text: String, opacity: f32) -> Result<(), EngineError> {
        self.update_proxy_color_lookup_impl(file_name, lut_text, opacity)
    }

    pub fn update_proxy_builtin_color_lookup(&self, look_id: String, opacity: f32) -> Result<(), EngineError> {
        self.update_proxy_builtin_color_lookup_impl(look_id, opacity)
    }

    /// Commits an imported `.cube` / `.3dl` / `.look` 3D LUT as a non-destructive Color Lookup adjustment layer.
    pub fn apply_color_lookup(&self, file_name: String, lut_text: String, opacity: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_color_lookup_impl(file_name, lut_text, opacity)
    }

    pub fn add_layer(&self, name: String) -> Result<Vec<LayerSummary>, EngineError> {
        self.add_layer_impl(name)
    }

    pub fn delete_active_layer(&self) -> Result<Vec<LayerSummary>, EngineError> {
        self.delete_active_layer_impl()
    }

    pub fn set_effect_target_all_layers(&self, all_layers: bool) -> Result<bool, EngineError> {
        self.set_effect_target_all_layers_impl(all_layers)
    }

    pub fn select_layer(&self, layer_id: u64) -> Result<(), EngineError> {
        self.select_layer_impl(layer_id)
    }

    pub fn set_layer_visibility(&self, layer_id: u64, visible: bool) -> Result<(), EngineError> {
        self.set_layer_visibility_impl(layer_id, visible)
    }

    pub fn set_layer_opacity(&self, layer_id: u64, opacity: f32) -> Result<(), EngineError> {
        self.set_layer_opacity_impl(layer_id, opacity)
    }

    pub fn set_layer_blend_mode(&self, layer_id: u64, blend_mode: String) -> Result<(), EngineError> {
        self.set_layer_blend_mode_impl(layer_id, blend_mode)
    }

    pub fn set_layer_locked(&self, layer_id: u64, locked: bool) -> Result<(), EngineError> {
        self.set_layer_locked_impl(layer_id, locked)
    }

    pub fn set_brush(
        &self,
        size: f32,
        hardness: f32,
        opacity: f32,
        flow: f32,
        color_hex: String,
    ) -> Result<(), EngineError> {
        self.set_brush_impl(size, hardness, opacity, flow, color_hex)
    }

    pub fn begin_live_stroke(
        &self,
        sample: StrokeSample,
        color_hex: String,
        is_eraser: bool,
    ) -> Result<(), EngineError> {
        self.begin_live_stroke_impl(sample, color_hex, is_eraser)
    }

    pub fn push_live_stroke(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        self.push_live_stroke_impl(samples)
    }

    pub fn finish_live_stroke(&self) -> Result<DocumentInfo, EngineError> {
        self.finish_live_stroke_impl()
    }

    pub fn cancel_live_stroke(&self) {
        self.cancel_live_stroke_impl()
    }

    /// Real-time 60 FPS incremental retouching (`smudge`, `dodge`, `burn`) using PhotoCraft's native `LiveDab` + dirty-rect compositing.
    pub fn begin_live_dab(
        &self,
        tool: String,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        strength: f32,
    ) -> Result<(), EngineError> {
        self.begin_live_dab_impl(tool, sample, size, hardness, strength)
    }

    pub fn push_live_dab(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        self.push_live_dab_impl(samples)
    }

    pub fn finish_live_dab(&self) -> Result<DocumentInfo, EngineError> {
        self.finish_live_dab_impl()
    }

    pub fn cancel_live_dab(&self) {
        self.cancel_live_dab_impl()
    }

    pub fn get_selection_bounds(&self) -> Option<SelectionBounds> {
        self.get_selection_bounds_impl()
    }

    pub fn select_rect(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        ellipse: bool,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_rect_impl(x, y, width, height, ellipse, mode)
    }

    /// Smart Object-Aware Wand: taps an object (`select.object` point mode) to detect its real
    /// boundary instead of raw RGB flood-fill, falling back to edge-aware `select.quick` if needed.
    pub fn select_object_at_point(
        &self,
        x: i32,
        y: i32,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_object_at_point_impl(x, y, mode)
    }

    pub fn select_magic_wand(
        &self,
        x: i32,
        y: i32,
        tolerance: u32,
        contiguous: bool,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_magic_wand_impl(x, y, tolerance, contiguous, mode)
    }

    /// One-tap automatic Subject selection (`select.subject`).
    pub fn select_subject(&self) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_subject_impl()
    }

    /// Edge-aware Quick Selection Brush (`select.quick`, defaults to `enhanceEdge: true`).
    pub fn select_quick_stroke(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_quick_stroke_impl(samples, size, subtract)
    }

    /// Quick Selection Brush with configurable `enhanceEdge` (true = soft/refined edge, false = crisp hard edge for graphics/icons).
    pub fn select_quick_stroke_pro(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
        enhance_edge: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_quick_stroke_pro_impl(samples, size, subtract, enhance_edge)
    }

    /// Instant manual selection brush: paint directly onto `doc.selection` to add (`subtract = false`)
    /// or erase (`subtract = true`) any area by hand with smooth edges.
    pub fn paint_selection_stroke(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.paint_selection_stroke_impl(samples, size, subtract)
    }

    pub fn select_inverse(&self) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_inverse_impl()
    }

    pub fn select_deselect(&self) -> Result<DocumentInfo, EngineError> {
        self.select_deselect_impl()
    }

    pub fn clear_selection_pixels(&self) -> Result<DocumentInfo, EngineError> {
        self.clear_selection_pixels_impl()
    }

    pub fn fill_selection_pixels(&self, color_hex: String) -> Result<DocumentInfo, EngineError> {
        self.fill_selection_pixels_impl(color_hex)
    }

    /// Content-Aware Object Removal (`edit.deleteAndFillSelection`): seamlessly removes the
    /// selected object and fills the region from surrounding photo context.
    pub fn content_aware_remove(&self) -> Result<DocumentInfo, EngineError> {
        self.content_aware_remove_impl()
    }

    pub fn reveal_selection_mask(&self) -> Result<DocumentInfo, EngineError> {
        self.reveal_selection_mask_impl()
    }

    /// Real-time 60 FPS Clone Stamp (`paint.cloneStamp`) using PhotoCraft's native `LiveRetouch`.
    pub fn begin_live_clone(
        &self,
        sample: StrokeSample,
        source_x: f32,
        source_y: f32,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        self.begin_live_clone_impl(sample, source_x, source_y, size, hardness, opacity)
    }

    pub fn push_live_clone(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        self.push_live_clone_impl(samples)
    }

    pub fn finish_live_clone(&self) -> Result<DocumentInfo, EngineError> {
        self.finish_live_clone_impl()
    }

    pub fn cancel_live_clone(&self) {
        self.cancel_live_clone_impl()
    }

    pub fn set_brush_dynamics(
        &self,
        spacing: f32,
        scatter: f32,
        size_jitter: f32,
        angle_jitter: f32,
        opacity_jitter: f32,
    ) -> Result<(), EngineError> {
        self.set_brush_dynamics_impl(spacing, scatter, size_jitter, angle_jitter, opacity_jitter)
    }

    /// Configures advanced PhotoCraft brush engine dynamics: Smoothing (Pulled String), Roundness (Calligraphy),
    /// Wet Edges (Watercolor), Brush Noise, Color Dynamics (Hue/Sat/Bright jitter), and Dual Brush.
    #[allow(clippy::too_many_arguments)]
    pub fn set_brush_pro_engine_dynamics(
        &self,
        smoothing: f32,
        pulled_string: bool,
        roundness: f32,
        wet_edges: bool,
        noise: bool,
        hue_jitter: f32,
        saturation_jitter: f32,
        brightness_jitter: f32,
        dual_brush_enabled: bool,
        dual_brush_size: f32,
        dual_brush_scatter: f32,
    ) -> Result<(), EngineError> {
        self.set_brush_pro_engine_dynamics_impl(smoothing, pulled_string, roundness, wet_edges, noise, hue_jitter, saturation_jitter, brightness_jitter, dual_brush_enabled, dual_brush_size, dual_brush_scatter)
    }

    pub fn import_abr_bytes(
        &self,
        file_name: String,
        bytes: Vec<u8>,
    ) -> Result<Vec<AbrBrushSummary>, EngineError> {
        self.import_abr_bytes_impl(file_name, bytes)
    }

    pub fn get_brush_presets(&self) -> Result<Vec<AbrBrushSummary>, EngineError> {
        self.get_brush_presets_impl()
    }

    pub fn select_brush_preset(&self, name: String) -> Result<AbrBrushSummary, EngineError> {
        self.select_brush_preset_impl(name)
    }

    pub fn reset_brush_to_round(&self) -> Result<(), EngineError> {
        self.reset_brush_to_round_impl()
    }

    pub fn begin_live_mixer(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        wet: f32,
        load: f32,
        mix: f32,
        flow: f32,
        color_hex: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.begin_live_mixer_impl(sample, size, hardness, wet, load, mix, flow, color_hex, sample_all_layers)
    }

    pub fn push_live_mixer(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        self.push_live_mixer_impl(samples)
    }

    pub fn finish_live_mixer(&self) -> Result<DocumentInfo, EngineError> {
        self.finish_live_mixer_impl()
    }

    pub fn begin_live_color_replacement(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        color_hex: String,
        mode: String,
        tolerance: f32,
    ) -> Result<(), EngineError> {
        self.begin_live_color_replacement_impl(sample, size, hardness, color_hex, mode, tolerance)
    }

    pub fn apply_patch_tool(
        &self,
        dx: i32,
        dy: i32,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_patch_tool_impl(dx, dy, mode)
    }

    pub fn apply_red_eye(
        &self,
        x: f32,
        y: f32,
        pupil_size: f32,
        darken: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_red_eye_impl(x, y, pupil_size, darken)
    }

    pub fn update_proxy_layer_style_stack(&self, effects_json: String) -> Result<(), EngineError> {
        self.update_proxy_layer_style_stack_impl(effects_json)
    }

    pub fn apply_layer_style_stack(&self, effects_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_layer_style_stack_impl(effects_json)
    }

    pub fn copy_active_layer_style(&self) -> Result<u32, EngineError> {
        self.copy_active_layer_style_impl()
    }

    pub fn paste_layer_style_to_active(&self) -> Result<DocumentInfo, EngineError> {
        self.paste_layer_style_to_active_impl()
    }

    pub fn update_proxy_content_aware_fill(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_content_aware_fill_impl(sampling, color_adaptation, rotation_adaptation, scale, mirror, sample_all_layers, output)
    }

    pub fn apply_content_aware_fill(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_content_aware_fill_impl(sampling, color_adaptation, rotation_adaptation, scale, mirror, sample_all_layers, output)
    }

    pub fn apply_remove_tool(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        close_loops: bool,
        sample_all_layers: bool,
        new_layer: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_remove_tool_impl(points, size, close_loops, sample_all_layers, new_layer)
    }

    pub fn apply_content_aware_move(
        &self,
        dx: f32,
        dy: f32,
        mode: String,
        structure: u8,
        color: u8,
        scale_x: f32,
        scale_y: f32,
        rotate_deg: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_content_aware_move_impl(dx, dy, mode, structure, color, scale_x, scale_y, rotate_deg, sample_all_layers)
    }

    pub fn update_proxy_content_aware_scale(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_content_aware_scale_impl(scale_x, scale_y, amount, protect_skin_tones)
    }

    pub fn apply_content_aware_scale(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_content_aware_scale_impl(scale_x, scale_y, amount, protect_skin_tones)
    }

    pub fn select_lasso(
        &self,
        points: Vec<StrokeSample>,
        mode: String,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_lasso_impl(points, mode, feather)
    }

    pub fn select_magnetic_lasso(
        &self,
        points: Vec<StrokeSample>,
        width: f32,
        contrast: f32,
        mode: String,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_magnetic_lasso_impl(points, width, contrast, mode, feather)
    }

    pub fn select_sky(
        &self,
        threshold: f32,
        softness: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_sky_impl(threshold, softness, mode, sample_all_layers)
    }

    pub fn select_color_range(
        &self,
        preset: String,
        color_hex: String,
        fuzziness: f32,
        invert: bool,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_color_range_impl(preset, color_hex, fuzziness, invert, mode, sample_all_layers)
    }

    pub fn select_focus_area(
        &self,
        range_pct: f32,
        noise_pct: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_focus_area_impl(range_pct, noise_pct, mode, sample_all_layers)
    }

    pub fn modify_selection(&self, op: String, radius: f32) -> Result<DocumentInfo, EngineError> {
        self.modify_selection_impl(op, radius)
    }

    pub fn grow_or_similar_selection(
        &self,
        similar: bool,
        tolerance: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.grow_or_similar_selection_impl(similar, tolerance, sample_all_layers)
    }

    pub fn toggle_quick_mask_mode(&self, on: bool) -> Result<bool, EngineError> {
        self.toggle_quick_mask_mode_impl(on)
    }

    pub fn is_quick_mask_active(&self) -> bool {
        self.is_quick_mask_active_impl()
    }

    pub fn update_proxy_select_sky(
        &self,
        threshold: f32,
        softness: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_select_sky_impl(threshold, softness, mode, sample_all_layers)
    }

    /// v2.0.1: Live coalesced proxy preview for Görsel Boyutlandır (Image Resize) before Uygula.
    pub fn update_proxy_image_resize(
        &self,
        width: u32,
        height: u32,
        resample: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_image_resize_impl(width, height, resample)
    }

    /// v2.0.1: Live coalesced proxy preview for Seçimi Değiştir (Expand/Contract/Border/Smooth/Feather) before Uygula.
    pub fn update_proxy_modify_selection(
        &self,
        op: String,
        radius: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_modify_selection_impl(op, radius)
    }

    /// v2.0.1: Live coalesced proxy preview for İçerik Duyarlı Taşıma (Content-Aware Move/Extend) before Uygula.
    pub fn update_proxy_content_aware_move(
        &self,
        dx: f32,
        dy: f32,
        mode: String,
        structure: u8,
        color: u8,
        scale_x: f32,
        scale_y: f32,
        rotate_deg: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_content_aware_move_impl(dx, dy, mode, structure, color, scale_x, scale_y, rotate_deg, sample_all_layers)
    }

    pub fn update_proxy_color_range(
        &self,
        preset: String,
        color_hex: String,
        fuzziness: f32,
        invert: bool,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_color_range_impl(preset, color_hex, fuzziness, invert, mode, sample_all_layers)
    }

    pub fn update_proxy_focus_area(
        &self,
        range_pct: f32,
        noise_pct: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_focus_area_impl(range_pct, noise_pct, mode, sample_all_layers)
    }

    pub fn begin_live_pencil(
        &self,
        sample: StrokeSample,
        color_hex: String,
    ) -> Result<(), EngineError> {
        self.begin_live_pencil_impl(sample, color_hex)
    }

    pub fn begin_live_background_eraser(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        tolerance: f32,
        limits: String,
        protect_foreground: bool,
    ) -> Result<(), EngineError> {
        self.begin_live_background_eraser_impl(sample, size, hardness, tolerance, limits, protect_foreground)
    }

    pub fn set_symmetry_mode(&self, mode: String, rotation_deg: f32) -> Result<String, EngineError> {
        self.set_symmetry_mode_impl(mode, rotation_deg)
    }

    pub fn apply_pencil_stroke(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        opacity: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_pencil_stroke_impl(points, size, opacity, color_hex)
    }

    pub fn apply_magic_eraser(
        &self,
        x: f32,
        y: f32,
        tolerance: f32,
        contiguous: bool,
        sample_all_layers: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_magic_eraser_impl(x, y, tolerance, contiguous, sample_all_layers, opacity)
    }

    pub fn apply_background_eraser(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        tolerance: f32,
        limits: String,
        protect_foreground: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_background_eraser_impl(points, size, hardness, tolerance, limits, protect_foreground)
    }

    pub fn apply_adjustment_brush(
        &self,
        points: Vec<StrokeSample>,
        kind: String,
        subtract: bool,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_adjustment_brush_impl(points, kind, subtract, size, hardness, opacity)
    }

    pub fn apply_history_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_history_brush_impl(points, size, hardness, opacity)
    }

    /// v2.9.39 — Boya Silgisi (Resmi Koru): runs `paint.historyBrush` with `eraseToHistory: true`
    /// so painted brush/pencil strokes are erased back to original pixels without punching transparent holes.
    pub fn apply_paint_eraser_stroke(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_paint_eraser_stroke_impl(points, size, hardness, opacity)
    }

    /// v2.9.54 — Real-time live Boya Silgisi: erases painted strokes immediately during drag
    /// and collapses the entire drag into a single Undo step on lift.
    pub fn begin_live_paint_eraser(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        self.begin_live_paint_eraser_impl(sample, size, hardness, opacity)
    }

    pub fn push_live_paint_eraser(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        self.push_live_paint_eraser_impl(samples)
    }

    pub fn finish_live_paint_eraser(&self) -> Result<DocumentInfo, EngineError> {
        self.finish_live_paint_eraser_impl()
    }

    pub fn cancel_live_paint_eraser(&self) {
        self.cancel_live_paint_eraser_impl()
    }

    pub fn apply_art_history_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
        style: String,
        area: f32,
        tolerance: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_art_history_brush_impl(points, size, hardness, opacity, style, area, tolerance)
    }

    pub fn configure_clone_source(
        &self,
        slot: u32,
        scale_x: f32,
        scale_y: f32,
        rotation_deg: f32,
        flip_h: bool,
        flip_v: bool,
        show_overlay: bool,
        overlay_opacity: f32,
    ) -> Result<(), EngineError> {
        self.configure_clone_source_impl(slot, scale_x, scale_y, rotation_deg, flip_h, flip_v, show_overlay, overlay_opacity)
    }

    pub fn reset_clone_source_transform(&self, slot: u32) -> Result<(), EngineError> {
        self.reset_clone_source_transform_impl(slot)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_healing_brush_pro(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        src_x: f32,
        src_y: f32,
        aligned: bool,
        sample_layer: String,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_healing_brush_pro_impl(points, size, hardness, src_x, src_y, aligned, sample_layer, mode)
    }

    pub fn apply_spot_healing_pro(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        spot_type: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_spot_healing_pro_impl(points, size, hardness, spot_type, sample_all_layers)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_patch_tool_pro(
        &self,
        dx: i32,
        dy: i32,
        mode: String,
        content_aware: bool,
        structure: u32,
        color: u32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_patch_tool_pro_impl(dx, dy, mode, content_aware, structure, color, sample_all_layers)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_retouch_pro(
        &self,
        tool: String,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        strength: f32,
        range: String,
        protect_tones: bool,
        finger_painting: bool,
        protect_detail: bool,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_retouch_pro_impl(tool, points, size, hardness, strength, range, protect_tones, finger_painting, protect_detail, sample_all_layers)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_content_aware_fill_pro(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        sampling_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        self.update_proxy_content_aware_fill_pro_impl(sampling, color_adaptation, rotation_adaptation, scale, mirror, sample_all_layers, sampling_strokes)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_content_aware_fill_pro(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
        sampling_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_content_aware_fill_pro_impl(sampling, color_adaptation, rotation_adaptation, scale, mirror, sample_all_layers, output, sampling_strokes)
    }

    pub fn update_proxy_content_aware_scale_pro(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        self.update_proxy_content_aware_scale_pro_impl(scale_x, scale_y, amount, protect_skin_tones, protect_strokes)
    }

    pub fn apply_content_aware_scale_pro(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_content_aware_scale_pro_impl(scale_x, scale_y, amount, protect_skin_tones, protect_strokes)
    }

    pub fn apply_healing_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        src_x: f32,
        src_y: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_healing_brush_impl(points, size, hardness, src_x, src_y, sample_all_layers)
    }

    pub fn set_layer_fill_opacity(&self, layer_id: u64, fill_opacity: f32) -> Result<DocumentInfo, EngineError> {
        self.set_layer_fill_opacity_impl(layer_id, fill_opacity)
    }

    pub fn set_layer_lock(&self, layer_id: u64, lock_key: String, locked: bool) -> Result<DocumentInfo, EngineError> {
        self.set_layer_lock_impl(layer_id, lock_key, locked)
    }

    pub fn set_layer_label_color(&self, layer_id: u64, color: String) -> Result<DocumentInfo, EngineError> {
        self.set_layer_label_color_impl(layer_id, color)
    }

    pub fn arrange_layer_extreme(&self, layer_id: u64, to_front: bool) -> Result<DocumentInfo, EngineError> {
        self.arrange_layer_extreme_impl(layer_id, to_front)
    }

    pub fn align_active_layer(&self, edge: String, align_to: String) -> Result<DocumentInfo, EngineError> {
        self.align_active_layer_impl(edge, align_to)
    }

    pub fn merge_group_layer(&self) -> Result<DocumentInfo, EngineError> {
        self.merge_group_layer_impl()
    }

    pub fn flatten_image(&self) -> Result<DocumentInfo, EngineError> {
        self.flatten_image_impl()
    }

    pub fn add_solid_color_layer(&self, hex_color: String) -> Result<DocumentInfo, EngineError> {
        self.add_solid_color_layer_impl(hex_color)
    }

    pub fn toggle_isolate_active_layer(&self) -> Result<bool, EngineError> {
        self.toggle_isolate_active_layer_impl()
    }

    pub fn smart_object_action(&self, action: String) -> Result<DocumentInfo, EngineError> {
        self.smart_object_action_impl(action)
    }

    pub fn layer_matting_action(&self, action: String, amount: f32, radius: f32) -> Result<DocumentInfo, EngineError> {
        self.layer_matting_action_impl(action, amount, radius)
    }

    pub fn layer_style_pro_action(&self, action: String, value: f32, altitude: f32) -> Result<DocumentInfo, EngineError> {
        self.layer_style_pro_action_impl(action, value, altitude)
    }

    pub fn update_proxy_mask_props(&self, density_pct: f32, feather_px: f32) -> Result<(), EngineError> {
        self.update_proxy_mask_props_impl(density_pct, feather_px)
    }

    pub fn apply_layer_mask_props(&self, density_pct: f32, feather_px: f32) -> Result<DocumentInfo, EngineError> {
        self.apply_layer_mask_props_impl(density_pct, feather_px)
    }

    pub fn set_mask_view_mode(&self, mode: String) -> Result<String, EngineError> {
        self.set_mask_view_mode_impl(mode)
    }

    pub fn mask_all_objects(&self) -> Result<DocumentInfo, EngineError> {
        self.mask_all_objects_impl()
    }

    pub fn mask_from_transparency(&self) -> Result<DocumentInfo, EngineError> {
        self.mask_from_transparency_impl()
    }

    pub fn mask_hide_selection(&self) -> Result<DocumentInfo, EngineError> {
        self.mask_hide_selection_impl()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_transform_pro(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
        interpolation: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_transform_pro_impl(dx, dy, scale_x_pct, scale_y_pct, rotate_deg, skew_x_deg, skew_y_deg, persp_x, persp_y, flip_h, flip_v, reference, interpolation)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_transform_pro(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_transform_pro_impl(dx, dy, scale_x_pct, scale_y_pct, rotate_deg, skew_x_deg, skew_y_deg, persp_x, persp_y, flip_h, flip_v, reference, interpolation)
    }

    pub fn update_proxy_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interpolation: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_warp_pro_impl(style, bend, h_distort, v_distort, vertical, interpolation)
    }

    pub fn apply_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_warp_pro_impl(style, bend, h_distort, v_distort, vertical, interpolation)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_refine_edge(
        &self,
        radius: f32,
        smart_radius: bool,
        smooth: f32,
        feather: f32,
        contrast: f32,
        shift_edge: f32,
        decontaminate: bool,
        decontaminate_amount: f32,
        output: String,
        view_mode: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_refine_edge_impl(radius, smart_radius, smooth, feather, contrast, shift_edge, decontaminate, decontaminate_amount, output, view_mode)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_refine_edge_pro(
        &self,
        radius: f32,
        smart_radius: bool,
        smooth: f32,
        feather: f32,
        contrast: f32,
        shift_edge: f32,
        decontaminate: bool,
        decontaminate_amount: f32,
        output: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_refine_edge_pro_impl(radius, smart_radius, smooth, feather, contrast, shift_edge, decontaminate, decontaminate_amount, output)
    }

    pub fn select_object_at(
        &self,
        x: f32,
        y: f32,
        mode: String,
        sample_all: bool,
        hard_edge: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_object_at_impl(x, y, mode, sample_all, hard_edge)
    }

    pub fn select_object_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        mode: String,
        sample_all: bool,
        hard_edge: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.select_object_rect_impl(x, y, w, h, mode, sample_all, hard_edge)
    }

    pub fn select_all_canvas(&self) -> Result<DocumentInfo, EngineError> {
        self.select_all_canvas_impl()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_transform_selection(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_transform_selection_impl(dx, dy, scale_x_pct, scale_y_pct, rotate_deg, skew_x_deg, skew_y_deg, persp_x, persp_y, flip_h, flip_v, reference)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_transform_selection(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_transform_selection_impl(dx, dy, scale_x_pct, scale_y_pct, rotate_deg, skew_x_deg, skew_y_deg, persp_x, persp_y, flip_h, flip_v, reference)
    }

    pub fn crop_canvas_with_angle(&self, x: i32, y: i32, width: i32, height: i32, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        self.crop_canvas_with_angle_impl(x, y, width, height, angle_deg)
    }

    pub fn canvas_size_pro(&self, width: u32, height: u32, anchor: String, extension: String, color_hex: String) -> Result<DocumentInfo, EngineError> {
        self.canvas_size_pro_impl(width, height, anchor, extension, color_hex)
    }

    pub fn trim_canvas(&self, based_on: String) -> Result<DocumentInfo, EngineError> {
        self.trim_canvas_impl(based_on)
    }

    pub fn reveal_all_canvas(&self) -> Result<DocumentInfo, EngineError> {
        self.reveal_all_canvas_impl()
    }

    pub fn rotate_canvas_arbitrary(&self, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        self.rotate_canvas_arbitrary_impl(angle_deg)
    }

    pub fn update_proxy_rotate_arbitrary(&self, angle_deg: f32) -> Result<(), EngineError> {
        self.update_proxy_rotate_arbitrary_impl(angle_deg)
    }

    pub fn update_proxy_canvas_size(
        &self,
        width: u32,
        height: u32,
        anchor: String,
        extension: String,
        color_hex: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_canvas_size_impl(width, height, anchor, extension, color_hex)
    }

    pub fn update_proxy_stroke_pro(
        &self,
        width_px: f32,
        color_hex: String,
        location: String,
        opacity_pct: f32,
        blend_mode: String,
    ) -> Result<(), EngineError> {
        self.update_proxy_stroke_pro_impl(width_px, color_hex, location, opacity_pct, blend_mode)
    }

    pub fn update_proxy_fade_last_edit(&self, opacity_pct: f32, blend_mode: String) -> Result<(), EngineError> {
        self.update_proxy_fade_last_edit_impl(opacity_pct, blend_mode)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_gradient_pro(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_gradient_pro_impl(from_x, from_y, to_x, to_y, style, stops_hex, reverse, dither, opacity)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_gradient_pro(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_gradient_pro_impl(from_x, from_y, to_x, to_y, style, stops_hex, reverse, dither, opacity)
    }

    pub fn apply_stroke_pro(
        &self,
        width_px: f32,
        color_hex: String,
        location: String,
        opacity_pct: f32,
        blend_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_stroke_pro_impl(width_px, color_hex, location, opacity_pct, blend_mode)
    }

    pub fn apply_fade_last_edit(&self, opacity_pct: f32, blend_mode: String) -> Result<DocumentInfo, EngineError> {
        self.apply_fade_last_edit_impl(opacity_pct, blend_mode)
    }

    pub fn update_proxy_filter_pro(&self, cmd_id: String, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_filter_pro_impl(cmd_id, params_json)
    }

    pub fn apply_filter_pro(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.apply_filter_pro_impl(cmd_id, params_json)
    }

    /// Returns the canonical upstream Filter Gallery catalogue JSON for all 47 artistic filters
    /// directly from `photocraft_algo::GalleryFilter::ALL` (key, name, category, command, params, usesColours).
    pub fn get_art_filter_gallery_catalog_json(&self) -> Result<String, EngineError> {
        self.get_art_filter_gallery_catalog_json_impl()
    }

    pub fn get_history_panel_data(&self) -> Result<HistoryPanelData, EngineError> {
        self.get_history_panel_data_impl()
    }

    pub fn select_history_state(&self, state_index: u32) -> Result<DocumentInfo, EngineError> {
        self.select_history_state_impl(state_index)
    }

    pub fn create_history_snapshot(&self, name: String) -> Result<HistoryPanelData, EngineError> {
        self.create_history_snapshot_impl(name)
    }

    pub fn select_history_snapshot(&self, snapshot_id: u64) -> Result<DocumentInfo, EngineError> {
        self.select_history_snapshot_impl(snapshot_id)
    }

    pub fn delete_history_snapshot(&self, snapshot_id: u64) -> Result<HistoryPanelData, EngineError> {
        self.delete_history_snapshot_impl(snapshot_id)
    }

    pub fn export_document_pro(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<Vec<u8>, EngineError> {
        self.export_document_pro_impl(format_ext, quality, scale_pct)
    }

    pub fn estimate_export_size_bytes(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<u64, EngineError> {
        self.estimate_export_size_bytes_impl(format_ext, quality, scale_pct)
    }

    pub fn combine_shape_layers_pro(&self, op: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        self.combine_shape_layers_pro_impl(op, layer_ids)
    }

    pub fn update_proxy_adjustment_layer_pro(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        self.update_proxy_adjustment_layer_pro_impl(kind, params_json)
    }

    pub fn create_adjustment_layer_pro(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.create_adjustment_layer_pro_impl(kind, params_json)
    }

    pub fn update_proxy_frame_layer_pro(&self, x: i32, y: i32, width: i32, height: i32, shape: String) -> Result<(), EngineError> {
        self.update_proxy_frame_layer_pro_impl(x, y, width, height, shape)
    }

    pub fn create_frame_layer_pro(&self, x: i32, y: i32, width: i32, height: i32, shape: String, name: String) -> Result<DocumentInfo, EngineError> {
        self.create_frame_layer_pro_impl(x, y, width, height, shape, name)
    }

    pub fn convert_active_layer_to_frame(&self, name: String) -> Result<DocumentInfo, EngineError> {
        self.convert_active_layer_to_frame_impl(name)
    }

    pub fn fit_active_frame_content(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        self.fit_active_frame_content_impl(mode)
    }

    pub fn update_proxy_vector_mask_shape_pro(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<(), EngineError> {
        self.update_proxy_vector_mask_shape_pro_impl(shape, cx_norm, cy_norm, w_norm, h_norm, invert)
    }

    pub fn apply_vector_mask_shape_pro(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_vector_mask_shape_pro_impl(shape, cx_norm, cy_norm, w_norm, h_norm, invert)
    }

    pub fn delete_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.delete_vector_mask_pro_impl()
    }

    pub fn rasterize_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.rasterize_vector_mask_pro_impl()
    }

    pub fn distribute_layers_pro(&self, mode: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        self.distribute_layers_pro_impl(mode, layer_ids)
    }

    pub fn align_layers_multi_pro(
        &self,
        edge: String,
        layer_ids: Vec<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        self.align_layers_multi_pro_impl(edge, layer_ids)
    }

    pub fn group_layers_multi_pro(
        &self,
        layer_ids: Vec<u64>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.group_layers_multi_pro_impl(layer_ids, name)
    }

    pub fn get_layer_effects_json(&self, layer_id: u64) -> Result<String, EngineError> {
        self.get_layer_effects_json_impl(layer_id)
    }

    pub fn apply_layer_effects_json_pro(
        &self,
        layer_id: u64,
        _effects_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_layer_effects_json_pro_impl(layer_id, _effects_json)
    }

    pub fn export_layer_bytes(
        &self,
        layer_id: u64,
        format_ext: String,
    ) -> Result<Vec<u8>, EngineError> {
        self.export_layer_bytes_impl(layer_id, format_ext)
    }

    pub fn list_swatches_json(&self) -> Result<String, EngineError> {
        self.list_swatches_json_impl()
    }

    pub fn add_swatch_pro(
        &self,
        name: String,
        color_hex: String,
        group: String,
    ) -> Result<String, EngineError> {
        self.add_swatch_pro_impl(name, color_hex, group)
    }

    pub fn new_swatch_group_pro(&self, name: String) -> Result<String, EngineError> {
        self.new_swatch_group_pro_impl(name)
    }

    pub fn import_swatches_bytes(&self, bytes: Vec<u8>, format: String) -> Result<String, EngineError> {
        self.import_swatches_bytes_impl(bytes, format)
    }

    pub fn export_swatches_bytes(&self, format: String, group: String) -> Result<Vec<u8>, EngineError> {
        self.export_swatches_bytes_impl(format, group)
    }

    pub fn list_document_presets_json(&self) -> Result<String, EngineError> {
        self.list_document_presets_json_impl()
    }

    pub fn save_document_preset_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        resolution_ppi: f32,
    ) -> Result<String, EngineError> {
        self.save_document_preset_pro_impl(name, width, height, resolution_ppi)
    }

    pub fn delete_document_preset_pro(&self, name: String) -> Result<String, EngineError> {
        self.delete_document_preset_pro_impl(name)
    }

    pub fn import_gradient_grd_bytes(&self, bytes: Vec<u8>, group_name: String) -> Result<String, EngineError> {
        self.import_gradient_grd_bytes_impl(bytes, group_name)
    }

    pub fn import_pattern_pat_bytes(&self, bytes: Vec<u8>) -> Result<String, EngineError> {
        self.import_pattern_pat_bytes_impl(bytes)
    }

    pub fn list_gradient_presets_json(&self) -> Result<String, EngineError> {
        self.list_gradient_presets_json_impl()
    }

    pub fn export_pattern_pat_bytes(&self) -> Result<Vec<u8>, EngineError> {
        self.export_pattern_pat_bytes_impl()
    }

    pub fn actions_list_json(&self) -> Result<String, EngineError> {
        self.actions_list_json_impl()
    }

    pub fn actions_get_json(&self, action_name: String) -> Result<String, EngineError> {
        self.actions_get_json_impl(action_name)
    }

    pub fn actions_record_start(
        &self,
        name: String,
        set_name: String,
        allow_tools: bool,
    ) -> Result<String, EngineError> {
        self.actions_record_start_impl(name, set_name, allow_tools)
    }

    pub fn actions_record_stop(&self) -> Result<String, EngineError> {
        self.actions_record_stop_impl()
    }

    pub fn actions_play(
        &self,
        action_name: String,
        from_step: i32,
        single_history_state: bool,
    ) -> Result<String, EngineError> {
        self.actions_play_impl(action_name, from_step, single_history_state)
    }

    pub fn actions_toggle_step(&self, action_name: String, step_index: u32) -> Result<String, EngineError> {
        self.actions_toggle_step_impl(action_name, step_index)
    }

    pub fn actions_delete(&self, action_name: String, step_index: i32) -> Result<String, EngineError> {
        self.actions_delete_impl(action_name, step_index)
    }

    pub fn actions_rename(&self, action_name: String, new_name: String) -> Result<String, EngineError> {
        self.actions_rename_impl(action_name, new_name)
    }

    pub fn actions_duplicate(&self, action_name: String) -> Result<String, EngineError> {
        self.actions_duplicate_impl(action_name)
    }

    pub fn actions_new_set(&self, set_name: String) -> Result<String, EngineError> {
        self.actions_new_set_impl(set_name)
    }

    pub fn actions_import_atn_bytes(
        &self,
        bytes: Vec<u8>,
        set_override: String,
        replace: bool,
    ) -> Result<String, EngineError> {
        self.actions_import_atn_bytes_impl(bytes, set_override, replace)
    }

    pub fn actions_export_atn_bytes(&self, set_name: String) -> Result<Vec<u8>, EngineError> {
        self.actions_export_atn_bytes_impl(set_name)
    }

    pub fn detect_faces_json(
        &self,
        min_score: f32,
        sample_all_layers: bool,
    ) -> Result<String, EngineError> {
        self.detect_faces_json_impl(min_score, sample_all_layers)
    }

    pub fn update_proxy_face_portrait_pro(
        &self,
        face_rect: Vec<f32>,
        landmarks: Vec<f32>,
        skin_smooth: f32,
        eye_bright: f32,
        teeth_whiten: f32,
        face_light: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_face_portrait_pro_impl(face_rect, landmarks, skin_smooth, eye_bright, teeth_whiten, face_light)
    }

    pub fn apply_face_portrait_pro(
        &self,
        face_rect: Vec<f32>,
        landmarks: Vec<f32>,
        skin_smooth: f32,
        eye_bright: f32,
        teeth_whiten: f32,
        face_light: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_face_portrait_pro_impl(face_rect, landmarks, skin_smooth, eye_bright, teeth_whiten, face_light)
    }

    pub fn color_samplers_list_json(&self, sample_size: u32) -> Result<String, EngineError> {
        self.color_samplers_list_json_impl(sample_size)
    }

    pub fn color_samplers_add_json(&self, x: f32, y: f32, sample_size: u32) -> Result<String, EngineError> {
        self.color_samplers_add_json_impl(x, y, sample_size)
    }

    pub fn color_samplers_move_json(
        &self,
        index: u32,
        x: f32,
        y: f32,
        sample_size: u32,
    ) -> Result<String, EngineError> {
        self.color_samplers_move_json_impl(index, x, y, sample_size)
    }

    pub fn color_samplers_delete_json(&self, index: u32) -> Result<String, EngineError> {
        self.color_samplers_delete_json_impl(index)
    }

    pub fn color_samplers_clear_json(&self) -> Result<String, EngineError> {
        self.color_samplers_clear_json_impl()
    }

    pub fn import_brush_abr_bytes(
        &self,
        bytes: Vec<u8>,
        group_name: String,
        select_first: bool,
    ) -> Result<String, EngineError> {
        self.import_brush_abr_bytes_impl(bytes, group_name, select_first)
    }

    pub fn import_brush_image_bytes(
        &self,
        bytes: Vec<u8>,
        file_name: String,
        brush_name: String,
    ) -> Result<String, EngineError> {
        self.import_brush_image_bytes_impl(bytes, file_name, brush_name)
    }

    pub fn set_brush_texture_pattern_pro(
        &self,
        pattern_id: String,
        scale: f32,
        enabled: bool,
    ) -> Result<String, EngineError> {
        self.set_brush_texture_pattern_pro_impl(pattern_id, scale, enabled)
    }

    pub fn rotate_brush_tip_pro(&self, degrees: f32) -> Result<String, EngineError> {
        self.rotate_brush_tip_pro_impl(degrees)
    }

    pub fn list_brush_presets_json(&self) -> Result<String, EngineError> {
        self.list_brush_presets_json_impl()
    }

    pub fn select_brush_preset_pro(&self, name: String) -> Result<String, EngineError> {
        self.select_brush_preset_pro_impl(name)
    }

    pub fn apply_pattern_stamp_stroke(
        &self,
        samples: Vec<StrokeSample>,
        pattern_id: String,
        scale: f32,
        angle: f32,
        aligned: bool,
        impressionist: bool,
        size_px: f32,
        hardness: f32,
        opacity: f32,
        blend_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_pattern_stamp_stroke_impl(samples, pattern_id, scale, angle, aligned, impressionist, size_px, hardness, opacity, blend_mode)
    }

    pub fn set_dual_colors_pro(&self, fg_hex: String, bg_hex: String) -> Result<String, EngineError> {
        self.set_dual_colors_pro_impl(fg_hex, bg_hex)
    }

    pub fn swap_dual_colors_pro(&self) -> Result<String, EngineError> {
        self.swap_dual_colors_pro_impl()
    }

    pub fn default_dual_colors_pro(&self) -> Result<String, EngineError> {
        self.default_dual_colors_pro_impl()
    }

    pub fn quick_fill_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        self.quick_fill_pro_impl(mode)
    }

    pub fn stamp_visible_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.stamp_visible_pro_impl()
    }

    pub fn stamp_down_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.stamp_down_pro_impl()
    }

    pub fn black_white_auto_json(&self) -> Result<String, EngineError> {
        self.black_white_auto_json_impl()
    }

    pub fn list_builtin_color_lookups_json(&self) -> Result<String, EngineError> {
        self.list_builtin_color_lookups_json_impl()
    }

    pub fn apply_builtin_color_lookup_pro(
        &self,
        look_id: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_builtin_color_lookup_pro_impl(look_id, opacity)
    }

    pub fn repeat_last_filter_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.repeat_last_filter_pro_impl()
    }

    pub fn list_shape_presets_json(&self) -> Result<String, EngineError> {
        self.list_shape_presets_json_impl()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_shape_preset(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
        rotation_deg: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_shape_preset_impl(preset_name, group_name, x0, y0, x1, y1, fill_hex, stroke_hex, stroke_width, keep_aspect, rotation_deg)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn place_shape_preset_pro(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
        rotation_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.place_shape_preset_pro_impl(preset_name, group_name, x0, y0, x1, y1, fill_hex, stroke_hex, stroke_width, keep_aspect, rotation_deg)
    }

    pub fn save_shape_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
        self.save_shape_preset_pro_impl(name, group_name)
    }

    pub fn reset_shape_presets_pro(&self) -> Result<String, EngineError> {
        self.reset_shape_presets_pro_impl()
    }

    pub fn list_style_presets_json(&self) -> Result<String, EngineError> {
        self.list_style_presets_json_impl()
    }

    pub fn apply_style_preset_pro(
        &self,
        preset_name: String,
        group_name: String,
        additive: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_style_preset_pro_impl(preset_name, group_name, additive)
    }

    pub fn save_style_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
        self.save_style_preset_pro_impl(name, group_name)
    }

    pub fn reset_style_presets_pro(&self) -> Result<String, EngineError> {
        self.reset_style_presets_pro_impl()
    }

    pub fn list_open_documents_json(&self) -> Result<String, EngineError> {
        self.list_open_documents_json_impl()
    }

    pub fn switch_document_tab_pro(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        self.switch_document_tab_pro_impl(index)
    }

    pub fn close_document_tab_pro(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        self.close_document_tab_pro_impl(index)
    }

    pub fn new_document_tab_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.new_document_tab_pro_impl(name, width, height, bg_mode)
    }

    pub fn list_export_presets_json(&self) -> Result<String, EngineError> {
        self.list_export_presets_json_impl()
    }

    pub fn save_export_preset_pro(
        &self,
        name: String,
        format: String,
        quality: u32,
        scale_pct: f32,
    ) -> Result<String, EngineError> {
        self.save_export_preset_pro_impl(name, format, quality, scale_pct)
    }

    pub fn rename_export_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        self.rename_export_preset_pro_impl(name, new_name)
    }

    pub fn delete_export_preset_pro(&self, name: String) -> Result<String, EngineError> {
        self.delete_export_preset_pro_impl(name)
    }

    pub fn list_recent_canvas_sizes_json(&self) -> Result<String, EngineError> {
        self.list_recent_canvas_sizes_json_impl()
    }

    pub fn record_recent_canvas_size_pro(
        &self,
        width: u32,
        height: u32,
        dpi: f32,
        bg_mode: String,
    ) -> Result<String, EngineError> {
        self.record_recent_canvas_size_pro_impl(width, height, dpi, bg_mode)
    }

    pub fn rename_document_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        self.rename_document_preset_pro_impl(name, new_name)
    }

    pub fn rename_history_snapshot_pro(
        &self,
        snapshot_id: u64,
        new_name: String,
    ) -> Result<HistoryPanelData, EngineError> {
        self.rename_history_snapshot_pro_impl(snapshot_id, new_name)
    }

    pub fn delete_history_state_pro(&self, state_index: Option<u32>) -> Result<DocumentInfo, EngineError> {
        self.delete_history_state_pro_impl(state_index)
    }

    pub fn new_document_from_history_pro(
        &self,
        state_index: Option<u32>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.new_document_from_history_pro_impl(state_index, name)
    }

    pub fn clear_history_states_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.clear_history_states_pro_impl()
    }

    /// Lock-free cancellation trigger — never blocks on `self.core.lock()` even during heavy CPU ops.
    pub fn request_cancel_pro(&self) {
        self.request_cancel_pro_impl()
    }

    pub fn cancel_active_jobs_pro(&self, job_id: Option<u64>) -> Result<String, EngineError> {
        self.cancel_active_jobs_pro_impl(job_id)
    }

    pub fn list_favorite_fonts_json(&self) -> Result<String, EngineError> {
        self.list_favorite_fonts_json_impl()
    }

    pub fn toggle_favorite_font_pro(&self, family: String) -> Result<String, EngineError> {
        self.toggle_favorite_font_pro_impl(family)
    }

    pub fn float_selection_pro(&self, copy: bool, dx: i32, dy: i32) -> Result<DocumentInfo, EngineError> {
        self.float_selection_pro_impl(copy, dx, dy)
    }

    pub fn drop_floating_selection_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.drop_floating_selection_pro_impl()
    }

    pub fn list_clone_sources_json(&self) -> Result<String, EngineError> {
        self.list_clone_sources_json_impl()
    }

    pub fn list_tool_presets_json(&self, tool_filter: String) -> Result<String, EngineError> {
        self.list_tool_presets_json_impl(tool_filter)
    }

    pub fn select_tool_preset_pro(&self, preset_name: String) -> Result<String, EngineError> {
        self.select_tool_preset_pro_impl(preset_name)
    }

    pub fn save_tool_preset_pro(&self, name: String, tool: String) -> Result<String, EngineError> {
        self.save_tool_preset_pro_impl(name, tool)
    }

    pub fn rename_tool_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        self.rename_tool_preset_pro_impl(name, new_name)
    }

    pub fn delete_tool_preset_pro(&self, name: String) -> Result<String, EngineError> {
        self.delete_tool_preset_pro_impl(name)
    }

    pub fn reset_tool_presets_pro(&self) -> Result<String, EngineError> {
        self.reset_tool_presets_pro_impl()
    }

    pub fn list_notes_json(&self) -> Result<String, EngineError> {
        self.list_notes_json_impl()
    }

    pub fn add_note_pro(
        &self,
        x: f32,
        y: f32,
        text: String,
        author: String,
        color_hex: String,
    ) -> Result<String, EngineError> {
        self.add_note_pro_impl(x, y, text, author, color_hex)
    }

    pub fn update_note_pro(
        &self,
        index: u32,
        text: String,
        author: String,
        color_hex: String,
    ) -> Result<String, EngineError> {
        self.update_note_pro_impl(index, text, author, color_hex)
    }

    pub fn delete_note_pro(&self, index: Option<u32>) -> Result<String, EngineError> {
        self.delete_note_pro_impl(index)
    }

    pub fn list_variables_json(&self) -> Result<String, EngineError> {
        self.list_variables_json_impl()
    }

    pub fn define_variable_pro(
        &self,
        var_name: String,
        layer_id: u64,
        var_type: String,
    ) -> Result<String, EngineError> {
        self.define_variable_pro_impl(var_name, layer_id, var_type)
    }

    pub fn save_variable_dataset_pro(
        &self,
        dataset_name: String,
        var_name: String,
        kind: String,
        value: String,
    ) -> Result<String, EngineError> {
        self.save_variable_dataset_pro_impl(dataset_name, var_name, kind, value)
    }

    pub fn apply_variable_dataset_pro(&self, dataset_name: String) -> Result<DocumentInfo, EngineError> {
        self.apply_variable_dataset_pro_impl(dataset_name)
    }

    pub fn list_channels_json(&self) -> Result<String, EngineError> {
        self.list_channels_json_impl()
    }

    pub fn new_alpha_channel_pro(&self, name: String, from_selection: bool) -> Result<DocumentInfo, EngineError> {
        self.new_alpha_channel_pro_impl(name, from_selection)
    }

    pub fn new_spot_channel_pro(
        &self,
        name: String,
        color_hex: String,
        solidity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.new_spot_channel_pro_impl(name, color_hex, solidity)
    }

    pub fn delete_channel_pro(&self, channel_name: String) -> Result<DocumentInfo, EngineError> {
        self.delete_channel_pro_impl(channel_name)
    }

    pub fn toggle_channel_visible_pro(&self, channel_name: String) -> Result<DocumentInfo, EngineError> {
        self.toggle_channel_visible_pro_impl(channel_name)
    }

    pub fn save_selection_as_channel_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
        self.save_selection_as_channel_pro_impl(name)
    }

    pub fn load_channel_as_selection_pro(&self, channel_name: String, invert: bool) -> Result<DocumentInfo, EngineError> {
        self.load_channel_as_selection_pro_impl(channel_name, invert)
    }

    pub fn split_channels_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.split_channels_pro_impl()
    }

    pub fn convert_multichannel_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.convert_multichannel_pro_impl()
    }

    pub fn apply_trap_pro(&self, width_px: u32) -> Result<DocumentInfo, EngineError> {
        self.apply_trap_pro_impl(width_px)
    }

    pub fn list_style_contours_json(&self) -> Result<String, EngineError> {
        self.list_style_contours_json_impl()
    }

    pub fn new_style_contour_pro(&self, name: String, preset_curve: String) -> Result<String, EngineError> {
        self.new_style_contour_pro_impl(name, preset_curve)
    }

    pub fn delete_style_contour_pro(&self, name: String) -> Result<String, EngineError> {
        self.delete_style_contour_pro_impl(name)
    }

    pub fn apply_smart_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interp: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_smart_warp_pro_impl(style, bend, h_distort, v_distort, vertical, interp)
    }

    pub fn set_warp_grid_size_pro(&self, size: u32) -> Result<DocumentInfo, EngineError> {
        self.set_warp_grid_size_pro_impl(size)
    }

    pub fn split_warp_grid_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        self.split_warp_grid_pro_impl(mode)
    }

    pub fn save_gradient_preset_pro(&self, name: String, stops_hex: Vec<String>) -> Result<String, EngineError> {
        self.save_gradient_preset_pro_impl(name, stops_hex)
    }

    pub fn apply_gradient_fill_layer_pro(
        &self,
        stops_hex: Vec<String>,
        style: String,
        angle_deg: f32,
        scale_pct: f32,
        reverse: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.apply_gradient_fill_layer_pro_impl(stops_hex, style, angle_deg, scale_pct, reverse)
    }

    pub fn reset_gradient_presets_pro(&self) -> Result<String, EngineError> {
        self.reset_gradient_presets_pro_impl()
    }

    pub fn rename_pattern_pro(&self, pattern_id: String, new_name: String) -> Result<String, EngineError> {
        self.rename_pattern_pro_impl(pattern_id, new_name)
    }

    pub fn delete_swatch_pro(&self, swatch_name: String, group_name: String) -> Result<String, EngineError> {
        self.delete_swatch_pro_impl(swatch_name, group_name)
    }

    pub fn rename_swatch_group_pro(&self, group_name: String, new_name: String) -> Result<String, EngineError> {
        self.rename_swatch_group_pro_impl(group_name, new_name)
    }

    pub fn reset_swatches_pro(&self) -> Result<String, EngineError> {
        self.reset_swatches_pro_impl()
    }

    pub fn get_active_smart_filters(&self) -> Result<Vec<SmartFilterItem>, EngineError> {
        self.get_active_smart_filters_impl()
    }

    pub fn new_smart_object_via_copy(&self) -> Result<DocumentInfo, EngineError> {
        self.new_smart_object_via_copy_impl()
    }

    pub fn replace_smart_object_contents_bytes(&self, bytes: Vec<u8>, ext: String) -> Result<DocumentInfo, EngineError> {
        self.replace_smart_object_contents_bytes_impl(bytes, ext)
    }

    pub fn set_smart_filter_visible(&self, index: u32, visible: bool) -> Result<DocumentInfo, EngineError> {
        self.set_smart_filter_visible_impl(index, visible)
    }

    pub fn delete_smart_filter(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        self.delete_smart_filter_impl(index)
    }

    pub fn move_smart_filter(&self, from_index: u32, to_index: u32) -> Result<DocumentInfo, EngineError> {
        self.move_smart_filter_impl(from_index, to_index)
    }

    pub fn clear_smart_filters(&self) -> Result<DocumentInfo, EngineError> {
        self.clear_smart_filters_impl()
    }

    /// Restores the last deselected selection (`select.reselect`) in one tap.
    pub fn reselect_pro(&self) -> Result<Option<SelectionBounds>, EngineError> {
        self.reselect_pro_impl()
    }

    /// Loads composite image luminosity as a soft selection (`select.loadLuminosity`) for glow/highlight grading.
    pub fn load_luminosity_selection_pro(&self) -> Result<Option<SelectionBounds>, EngineError> {
        self.load_luminosity_selection_pro_impl()
    }

    /// Cuts the active selection onto a new layer (`layer.new.layerViaCut`), respecting non-background layer locks
    /// and collapsing Background conversion + cut + deselect into a single Undo step.
    pub fn layer_via_cut_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.layer_via_cut_pro_impl()
    }

    pub fn vector_mask_action_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
        self.vector_mask_action_pro_impl(action)
    }

    pub fn edit_vector_mask_props_pro(
        &self,
        density_pct: f32,
        feather_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        self.edit_vector_mask_props_pro_impl(density_pct, feather_px)
    }

    pub fn get_vector_mask_info_json(&self) -> Result<String, EngineError> {
        self.get_vector_mask_info_json_impl()
    }

    pub fn selection_to_work_path_pro(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        self.selection_to_work_path_pro_impl(tolerance_px)
    }

    pub fn selection_to_shape_layer_pro(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        self.selection_to_shape_layer_pro_impl(tolerance_px)
    }

    pub fn toggle_layer_mask_linked_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.toggle_layer_mask_linked_pro_impl()
    }

    pub fn move_layer_mask_to_pro(
        &self,
        target_layer_id: u64,
        copy_mask: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.move_layer_mask_to_pro_impl(target_layer_id, copy_mask)
    }

    pub fn mixer_brush_load_color_pro(&self, color_hex: Option<String>) -> Result<(), EngineError> {
        self.mixer_brush_load_color_pro_impl(color_hex)
    }

    pub fn mixer_brush_load_from_canvas_pro(
        &self,
        x: f32,
        y: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.mixer_brush_load_from_canvas_pro_impl(x, y, sample_all_layers)
    }

    pub fn mixer_brush_clean_pro(&self) -> Result<(), EngineError> {
        self.mixer_brush_clean_pro_impl()
    }

    pub fn mixer_brush_sample_stroke_pro(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        self.mixer_brush_sample_stroke_pro_impl(samples, size, sample_all_layers)
    }

    pub fn mixer_brush_toggle_pro(
        &self,
        setting: String,
        on: Option<bool>,
    ) -> Result<bool, EngineError> {
        self.mixer_brush_toggle_pro_impl(setting, on)
    }

    pub fn save_brush_preset_pro(
        &self,
        name: String,
        capture_size: bool,
        tool_settings: bool,
        capture_color: bool,
    ) -> Result<String, EngineError> {
        self.save_brush_preset_pro_impl(name, capture_size, tool_settings, capture_color)
    }

    pub fn update_brush_preset_pro(&self, name: Option<String>) -> Result<(), EngineError> {
        self.update_brush_preset_pro_impl(name)
    }

    pub fn rename_brush_preset_pro(&self, name: String, new_name: String) -> Result<(), EngineError> {
        self.rename_brush_preset_pro_impl(name, new_name)
    }

    pub fn delete_brush_preset_pro(&self, name: String) -> Result<(), EngineError> {
        self.delete_brush_preset_pro_impl(name)
    }

    pub fn move_brush_preset_pro(
        &self,
        name: String,
        target_group: Option<String>,
        before_name: Option<String>,
    ) -> Result<(), EngineError> {
        self.move_brush_preset_pro_impl(name, target_group, before_name)
    }

    pub fn brush_preset_group_action_pro(
        &self,
        action: String,
        group: String,
        new_name_or_target: Option<String>,
    ) -> Result<(), EngineError> {
        self.brush_preset_group_action_pro_impl(action, group, new_name_or_target)
    }

    pub fn get_brush_settings_json(&self) -> Result<String, EngineError> {
        self.get_brush_settings_json_impl()
    }

    pub fn reset_brush_settings_pro(&self) -> Result<String, EngineError> {
        self.reset_brush_settings_pro_impl()
    }

    pub fn paint_gradient_pro(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        style: String,
        stops_json: String,
        reverse: bool,
        dither: bool,
        opacity_pct: f32,
        blend_mode: String,
        target: String,
    ) -> Result<DocumentInfo, EngineError> {
        self.paint_gradient_pro_impl(x0, y0, x1, y1, style, stops_json, reverse, dither, opacity_pct, blend_mode, target)
    }

    pub fn get_gradient_fill_json(&self) -> Result<String, EngineError> {
        self.get_gradient_fill_json_impl()
    }

    pub fn set_gradient_fill_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        self.set_gradient_fill_pro_impl(params_json)
    }

    pub fn edit_gradient_fill_stop_pro(
        &self,
        action: String,
        kind: String,
        index: Option<u32>,
        location: Option<f32>,
        color_hex: Option<String>,
        opacity_pct: Option<f32>,
    ) -> Result<DocumentInfo, EngineError> {
        self.edit_gradient_fill_stop_pro_impl(action, kind, index, location, color_hex, opacity_pct)
    }

    pub fn export_patterns_pat_pro(
        &self,
        out_path: String,
        pattern_names: Vec<String>,
    ) -> Result<String, EngineError> {
        self.export_patterns_pat_pro_impl(out_path, pattern_names)
    }

    /// Copies the merged visible composite (`edit.copyMerged`) and pastes it as a new layer (`edit.paste`)
    /// in a single Undo step, preserving all underlying layers untouched.
    pub fn copy_merged_to_new_layer_pro(&self) -> Result<DocumentInfo, EngineError> {
        self.copy_merged_to_new_layer_pro_impl()
    }

    /// Defines a reusable brush/signature/watermark stamp from the active selection (or canvas)
    /// via `brush.defineFromSelection` and selects it immediately.
    pub fn define_brush_from_selection_pro(&self, name: String) -> Result<String, EngineError> {
        self.define_brush_from_selection_pro_impl(name)
    }

    /// Enables or disables non-destructive Color Blindness Soft Proofing (`protanopia`, `deuteranopia`, `off`)
    /// in both the PhotoCraft engine session and the 120 FPS Vulkan GPU blit shader.
    pub fn set_color_blindness_proof_pro(&self, mode: String) -> Result<String, EngineError> {
        self.set_color_blindness_proof_pro_impl(mode)
    }

    /// Returns the active color blindness proof mode (`off`, `protanopia`, or `deuteranopia`).
    pub fn get_color_blindness_proof_pro(&self) -> String {
        self.get_color_blindness_proof_pro_impl()
    }

    /// Lists saved vector path names on the active document for Custom Path Symmetry.
    pub fn list_saved_paths_pro(&self) -> Result<Vec<String>, EngineError> {
        self.list_saved_paths_pro_impl()
    }

    /// Duplicates the active document into a new tab (`image.duplicate`) so the user can experiment
    /// without touching the original document.
    pub fn duplicate_document_pro(
        &self,
        name: String,
        merged_only: bool,
    ) -> Result<DocumentInfo, EngineError> {
        self.duplicate_document_pro_impl(name, merged_only)
    }

    /// Toggles Layers panel isolation (`select.isolateLayers`) for the currently selected layer(s)
    /// and returns the list of isolated layer IDs (empty when isolation is turned off).
    pub fn toggle_isolate_active_layer_pro(&self) -> Result<Vec<u64>, EngineError> {
        self.toggle_isolate_active_layer_pro_impl()
    }

    /// Purges undo/history RAM caches (`edit.purge.histories`) to reclaim mobile memory on large documents.
    pub fn purge_history_ram_pro(&self) -> Result<String, EngineError> {
        self.purge_history_ram_pro_impl()
    }
}
