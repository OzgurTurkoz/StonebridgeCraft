use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::EngineCore;
use super::types::{EngineError, TextProExtras};

pub(super) fn smoothstep01(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub(super) fn auto_unlock_background_if_active(session: &mut Session) {
    let is_bg = session
        .active()
        .and_then(|ds| {
            let aid = ds.active_layer()?;
            let bg_id = ds.doc().background().map(|l| l.id)?;
            Some(aid == bg_id)
        })
        .unwrap_or(false);
    if is_bg {
        let _ = session.execute("layer.new.layerFromBackground", json!({}));
    }
}

pub(super) fn insert_layer_below_recursive(
    layers: &mut Vec<Layer>,
    target: LayerId,
    new_layer: &mut Option<Layer>,
) -> bool {
    if let Some(pos) = layers.iter().position(|l| l.id == target) {
        if let Some(nl) = new_layer.take() {
            layers.insert(pos, nl);
        }
        return true;
    }
    for layer in layers.iter_mut() {
        if let LayerContent::Group(ref mut grp) = layer.content {
            if insert_layer_below_recursive(&mut grp.children, target, new_layer) {
                return true;
            }
        }
    }
    false
}

pub(super) fn hide_layer_and_above_recursive(layers: &mut [Layer], target: LayerId) -> bool {
    let mut found = false;
    for layer in layers.iter_mut() {
        if found {
            layer.visible = false;
        } else if layer.id == target {
            layer.visible = false;
            found = true;
        } else if let LayerContent::Group(ref mut grp) = layer.content {
            if hide_layer_and_above_recursive(&mut grp.children, target) {
                found = true;
            }
        }
    }
    found
}

pub(super) fn has_visible_content_recursive(layers: &[Layer]) -> bool {
    layers.iter().any(|l| {
        if !l.visible {
            return false;
        }
        match &l.content {
            LayerContent::Group(grp) => has_visible_content_recursive(&grp.children),
            _ => true,
        }
    })
}

pub(super) fn unlock_initial_background_layer(session: &mut Session) {
    if let Some(ds) = session.active_mut() {
        let doc = Arc::make_mut(ds.doc_mut());
        if let Some(bg) = doc.layers.first_mut() {
            bg.locks = Default::default();
        }
    }
}

pub(super) fn sync_color_blindness_gpu_locked(guard: &EngineCore) {
    let gpu_code = guard
        .session
        .active()
        .map(|ds| {
            let pv = guard.session.color.proof(ds.doc().id);
            if !pv.enabled {
                0u32
            } else {
                match pv.setup.kind.id() {
                    "colorBlindnessProtanopia" => 1u32,
                    "colorBlindnessDeuteranopia" => 2u32,
                    _ => 0u32,
                }
            }
        })
        .unwrap_or(0u32);
    #[cfg(target_os = "android")]
    crate::surface_jni::set_color_blindness_mode(gpu_code);
    #[cfg(not(target_os = "android"))]
    let _ = gpu_code;
}

pub(super) fn clear_live_sessions_on_doc_switch(guard: &mut EngineCore) {
    guard.clear_all_live_sessions();
    guard.ai_matte_before_past = None;
    guard.cached_proxy_base = None;
    guard.transform_hidden_layer = None;
    guard.dismiss_compare();
    guard.original_snapshot = guard.session.active().map(|ds| Arc::clone(ds.doc()));
    sync_color_blindness_gpu_locked(guard);
}

pub(super) fn history_past_len(session: &Session) -> usize {
    session.active().map(|st| st.history.past_len()).unwrap_or(0)
}

pub(super) fn collapse_history_since(session: &mut Session, before_past_len: usize, label: Option<&str>) {
    if let Some(st) = session.active_mut() {
        while st.history.past_len() > before_past_len + 1 {
            if !st.history.purge_last() {
                break;
            }
        }
        if let Some(lbl) = label {
            if st.history.past_len() > before_past_len {
                st.history.set_current_label(lbl);
            }
        }
    }
}

pub(super) fn rollback_history_to(session: &mut Session, before_past_len: usize) {
    while history_past_len(session) > before_past_len {
        if !session.rollback() {
            break;
        }
    }
}

pub(super) fn exact_layer_bounds_locked(doc: &Document, layer: &Layer) -> Option<Rect> {
    if let Some(f) = &layer.frame {
        let fb = f.bounds();
        return if fb.is_empty() { None } else { Some(fb) };
    }
    match &layer.content {
        LayerContent::Group(_) => None,
        LayerContent::Raster(surf) => {
            let cb = surf.content_bounds();
            if cb.is_empty() { None } else { Some(cb) }
        }
        LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_) => {
            let canvas = doc.bounds();
            let b = photocraft_compose::layer_bounds(layer, canvas);
            if !b.is_empty() {
                return Some(b);
            }
            // Fallback: render layer once into canvas bounds and scan alpha > 0.02 bbox
            let buf = photocraft_compose::render_layer_in(doc, layer, canvas);
            if buf.rect.is_empty() || buf.px.is_empty() {
                return None;
            }
            let rw = buf.rect.width().max(1) as usize;
            let rh = buf.rect.height().max(1) as usize;
            let mut min_x = i32::MAX;
            let mut min_y = i32::MAX;
            let mut max_x = i32::MIN;
            let mut max_y = i32::MIN;
            for y in 0..rh {
                let row = y * rw;
                for x in 0..rw {
                    if buf.px[row + x][3] > 0.02 {
                        let dx = buf.rect.x0 + x as i32;
                        let dy = buf.rect.y0 + y as i32;
                        min_x = min_x.min(dx);
                        min_y = min_y.min(dy);
                        max_x = max_x.max(dx + 1);
                        max_y = max_y.max(dy + 1);
                    }
                }
            }
            if min_x < max_x && min_y < max_y {
                Some(Rect::new(min_x, min_y, max_x, max_y))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn render_layer_thumbnail_from_region(
    doc: &Document,
    layer: &Layer,
    region: Rect,
    tw: u32,
    th: u32,
    skip_transparent: bool,
) -> Vec<u8> {
    let mut rgba = vec![0u8; (tw as usize) * (th as usize) * 4];
    if region.is_empty() {
        return rgba;
    }
    let bw = region.width().max(1) as f32;
    let bh = region.height().max(1) as f32;
    let sx_step = bw / tw.max(1) as f32;
    let sy_step = bh / th.max(1) as f32;
    let mask_ref = layer.mask.as_ref().filter(|m| m.enabled);

    if let LayerContent::Raster(surf) = &layer.content {
        for y in 0..th {
            let dy = region.y0 + ((y as f32 + 0.5) * sy_step) as i32;
            for x in 0..tw {
                let dx = region.x0 + ((x as f32 + 0.5) * sx_step) as i32;
                let p = surf.rgba(dx, dy);
                let mut a = p[3].clamp(0.0, 1.0);
                if let Some(m) = mask_ref {
                    a *= m.value(dx, dy).clamp(0.0, 1.0);
                }
                if skip_transparent && a <= 0.002 {
                    continue;
                }
                let o = ((y as usize) * (tw as usize) + (x as usize)) * 4;
                rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 3] = (a * 255.0).round() as u8;
            }
        }
        return rgba;
    }

    // Text, Shape, Smart: render through PhotoCraft compositor
    let buf = photocraft_compose::render_layer_in(doc, layer, region);
    if buf.rect.is_empty() || buf.px.is_empty() {
        return rgba;
    }
    let rw = buf.rect.width().max(1) as i32;
    let rh = buf.rect.height().max(1) as i32;
    for y in 0..th {
        let dy = region.y0 + ((y as f32 + 0.5) * sy_step) as i32;
        let ly = dy - buf.rect.y0;
        if ly < 0 || ly >= rh {
            continue;
        }
        for x in 0..tw {
            let dx = region.x0 + ((x as f32 + 0.5) * sx_step) as i32;
            let lx = dx - buf.rect.x0;
            if lx < 0 || lx >= rw {
                continue;
            }
            let p = buf.px[(ly as usize) * (rw as usize) + (lx as usize)];
            let a = p[3].clamp(0.0, 1.0);
            if skip_transparent && a <= 0.002 {
                continue;
            }
            let o = ((y as usize) * (tw as usize) + (x as usize)) * 4;
            rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[o + 3] = (a * 255.0).round() as u8;
        }
    }
    rgba
}

pub(super) fn ks_b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i + 3 <= input.len() {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8) | (input[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = input.len() - i;
    if rem == 1 {
        let n = (input[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

pub(super) fn ks_b64_decode(input: &str) -> Result<Vec<u8>, EngineError> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: "Geçersiz base64 verisi".into(),
                })
            }
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

pub(super) fn rgba_to_hex_str(c: [f32; 4]) -> String {
    let r = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

pub(super) fn normalize_sampler_size(sz: u32) -> u32 {
    match sz {
        0..=1 => 1,
        2..=3 => 3,
        4..=7 => 5,
        8..=20 => 11,
        21..=40 => 31,
        41..=75 => 51,
        _ => 101,
    }
}

pub(super) fn ellipse_mask(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32, feather: f32) -> f32 {
    let dx = (px - cx) / rx.max(1.0);
    let dy = (py - cy) / ry.max(1.0);
    let d = (dx * dx + dy * dy).sqrt();
    if d >= 1.0 {
        return 0.0;
    }
    let inner = (1.0 - feather.clamp(0.05, 0.95)).max(0.0);
    if d <= inner {
        1.0
    } else {
        let t = ((d - inner) / (1.0 - inner).max(0.01)).clamp(0.0, 1.0);
        1.0 - (t * t * (3.0 - 2.0 * t))
    }
}

pub(super) fn collect_visible_content_layers_rec(layers: &[Layer], out: &mut Vec<LayerId>) {
    for l in layers {
        if !l.visible || l.locks.all {
            continue;
        }
        match &l.content {
            LayerContent::Group(g) => {
                collect_visible_content_layers_rec(&g.children, out);
            }
            LayerContent::Raster(_)
            | LayerContent::Smart(_)
            | LayerContent::Text(_)
            | LayerContent::Shape(_) => {
                if !l.locks.pixels {
                    out.push(l.id);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn collect_visible_content_layers(doc: &Document) -> Vec<LayerId> {
    let mut out = Vec::new();
    collect_visible_content_layers_rec(&doc.layers, &mut out);
    out
}

pub(super) fn resolve_explicit_target_layer(doc: &Document, active: Option<LayerId>) -> Result<LayerId, EngineError> {
    if let Some(aid) = active {
        let l = doc.layer(aid).ok_or_else(|| EngineError::CommandFailed {
            detail: "Seçili katman bulunamadı".into(),
        })?;
        if !l.visible || l.locks.all || l.locks.pixels {
            return Err(EngineError::CommandFailed {
                detail: "Seçili katman gizli veya kilitli".into(),
            });
        }
        if matches!(l.content, LayerContent::Group(_) | LayerContent::Adjustment(_)) {
            return Err(EngineError::CommandFailed {
                detail: "Seçili katman içerik katmanı değil".into(),
            });
        }
        Ok(aid)
    } else {
        collect_visible_content_layers(doc)
            .last()
            .copied()
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "İşlem uygulanacak görünür katman bulunamadı".into(),
            })
    }
}

fn find_editable_below_in_list(layers: &[Layer], aid: LayerId, bg_id: Option<LayerId>) -> Option<Option<LayerId>> {
    for (idx, l) in layers.iter().enumerate() {
        if l.id == aid {
            for cand in layers[..idx].iter().rev() {
                let is_bg = bg_id == Some(cand.id);
                if cand.visible
                    && !cand.locks.all
                    && (is_bg || !cand.locks.pixels)
                    && !matches!(cand.content, LayerContent::Adjustment(_) | LayerContent::Group(_))
                {
                    return Some(Some(cand.id));
                }
            }
            return Some(None);
        }
        if let LayerContent::Group(grp) = &l.content {
            if let Some(res) = find_editable_below_in_list(&grp.children, aid, bg_id) {
                return Some(res);
            }
        }
    }
    None
}

pub(super) fn resolve_editable_pixel_layer_with_adj_fallback(
    doc: &Document,
    active: Option<LayerId>,
) -> Result<LayerId, EngineError> {
    if let Some(aid) = active {
        if let Some(l) = doc.layer(aid) {
            if matches!(l.content, LayerContent::Adjustment(_)) {
                let bg_id = doc.background().map(|b| b.id);
                if let Some(Some(below_id)) = find_editable_below_in_list(&doc.layers, aid, bg_id) {
                    let is_bg = bg_id == Some(below_id);
                    if is_bg || is_layer_effectively_editable(&doc.layers, below_id) == Some(true) {
                        return Ok(below_id);
                    }
                }
                return collect_visible_content_layers(doc)
                    .last()
                    .copied()
                    .or_else(|| find_primary_photo_raster_layer(doc, None).map(|(id, _)| id))
                    .ok_or_else(|| EngineError::CommandFailed {
                        detail: "Ayar katmanının altında düzenlenebilir görsel katmanı bulunamadı".into(),
                    });
            }
        }
    }
    resolve_explicit_target_layer(doc, active)
}

pub(super) fn is_layer_effectively_editable(layers: &[Layer], target: LayerId) -> Option<bool> {
    fn walk(layers: &[Layer], target: LayerId, parent_blocked: bool) -> Option<bool> {
        for l in layers {
            let self_blocked = parent_blocked || !l.visible || l.locks.all || l.locks.pixels;
            if l.id == target {
                return Some(!self_blocked);
            }
            if let LayerContent::Group(grp) = &l.content {
                if let Some(res) = walk(&grp.children, target, self_blocked) {
                    return Some(res);
                }
            }
        }
        None
    }
    walk(layers, target, false)
}

pub(super) fn find_primary_photo_raster_layer(doc: &Document, active: Option<LayerId>) -> Option<(LayerId, bool)> {
    let bg_id = doc.background().map(|b| b.id);
    if let Some(aid) = active {
        let l = doc.layer(aid)?;
        let is_bg = bg_id == Some(l.id);
        if !l.visible || l.locks.all || (!is_bg && l.locks.pixels) {
            return None;
        }
        if !is_bg && is_layer_effectively_editable(&doc.layers, l.id) != Some(true) {
            return None;
        }
        if matches!(l.content, LayerContent::Raster(_)) {
            return Some((l.id, l.locks.pixels));
        }
        return None;
    }
    doc.layers
        .iter()
        .find(|l| {
            let is_bg = bg_id == Some(l.id);
            l.visible
                && !l.locks.all
                && (is_bg || !l.locks.pixels)
                && matches!(l.content, LayerContent::Raster(_))
        })
        .map(|l| (l.id, l.locks.pixels))
}

pub(super) fn buffer_to_rgba8_surface(buf: &photocraft_compose::Buffer) -> Surface {
    let mut bytes = Vec::with_capacity(buf.px.len() * 4);
    for p in &buf.px {
        bytes.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        bytes.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        bytes.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        bytes.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
    Surface::from_interleaved(fmt, buf.rect, &bytes)
}

pub(super) fn flatten_to_surface(doc: &Document) -> Surface {
    let flat = photocraft_compose::flatten(doc);
    buffer_to_rgba8_surface(&flat)
}

pub(super) fn set_only_layer_visible_recursive(layers: &mut [Layer], target: LayerId) -> bool {
    let mut found = false;
    for l in layers.iter_mut() {
        if l.id == target {
            l.visible = true;
            found = true;
        } else if let LayerContent::Group(ref mut g) = l.content {
            let inside = set_only_layer_visible_recursive(&mut g.children, target);
            l.visible = inside;
            if inside {
                found = true;
            }
        } else {
            l.visible = false;
        }
    }
    found
}

pub(super) fn ensure_paint_target_unlocked_locked(
    session: &mut Session,
    target_id: LayerId,
    before_past: usize,
) -> Result<(), EngineError> {
    let (is_default_bg, is_locked) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let is_bg = doc.background().map(|l| l.id) == Some(target_id);
        let locked = doc
            .layer(target_id)
            .map(|l| l.locks.pixels || l.locks.all)
            .unwrap_or(false);
        (is_bg, locked)
    };
    if !is_default_bg && is_locked {
        return Err(EngineError::CommandFailed {
            detail: "Katman kilitli — boyamak için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
        });
    }
    session.set_active_layer(Some(target_id));
    if is_default_bg {
        if let Err(e) = session.execute("layer.new.layerFromBackground", json!({})) {
            rollback_history_to(session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
    }
    Ok(())
}

pub(super) fn extract_render_transform_params(cmd_id: &str, params: &mut Value) -> (f64, f64, f64) {
    let is_movable_render = matches!(
        cmd_id,
        "filter.render.tree" | "filter.render.flame" | "filter.render.pictureFrame"
    );
    if !is_movable_render {
        return (0.0, 0.0, 1.0);
    }
    if let Some(obj) = params.as_object_mut() {
        let ox = obj.remove("offsetXNorm").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let oy = obj.remove("offsetYNorm").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let rs = obj.remove("renderScale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.25, 2.5);
        return (ox, oy, rs);
    }
    (0.0, 0.0, 1.0)
}

pub(super) fn apply_render_transform_if_needed(session: &mut Session, ox: f64, oy: f64, rs: f64) {
    if ox.abs() <= 1e-4 && oy.abs() <= 1e-4 && (rs - 1.0).abs() <= 1e-3 {
        return;
    }
    let (doc_w, doc_h) = match session.active() {
        Some(ds) => (ds.doc().size.width.max(1) as f64, ds.doc().size.height.max(1) as f64),
        None => return,
    };
    let _ = session.execute(
        "edit.transform",
        json!({
            "dx": ox * doc_w,
            "dy": oy * doc_h,
            "scaleX": (rs * 100.0).clamp(25.0, 250.0),
            "scaleY": (rs * 100.0).clamp(25.0, 250.0),
            "rotate": 0.0,
            "interpolation": "bicubic"
        }),
    );
}

pub(super) fn commit_generated_doc_into_active(
    guard: &mut EngineCore,
    orig_doc_count: usize,
    generated_idx: usize,
    history_label: &str,
) -> Result<(), EngineError> {
    let new_doc = guard
        .session
        .documents()
        .get(generated_idx)
        .map(|ds| (**ds.doc()).clone())
        .ok_or_else(|| EngineError::CommandFailed {
            detail: "Oluşturulan belge okunamadı".into(),
        })?;
    while guard.session.documents().len() > orig_doc_count {
        let _ = guard.session.close(orig_doc_count);
    }
    if orig_doc_count > 0 {
        let _ = guard.session.set_active(orig_doc_count - 1);
        guard
            .session
            .edit(history_label, |doc, active| {
                *doc = new_doc.clone();
                *active = doc.layers.last().map(|l| l.id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let top_id = guard
            .session
            .active()
            .and_then(|ds| ds.doc().layers.last().map(|l| l.id));
        guard.session.set_active_layer(top_id);
    } else {
        let idx = guard.session.add_document(new_doc, None);
        guard.session.set_active(idx);
    }
    Ok(())
}

#[inline]
pub(crate) fn safe_f32(val: f32, default: f32) -> f32 {
    if val.is_finite() { val } else { default }
}

#[inline]
pub(crate) fn safe_f64(val: f64, default: f64) -> f64 {
    if val.is_finite() { val } else { default }
}

#[inline]
pub(crate) fn safe_clamp_f32(val: f32, min: f32, max: f32, default: f32) -> f32 {
    safe_f32(val, default).clamp(min, max)
}

#[inline]
pub(crate) fn safe_clamp_f64(val: f64, min: f64, max: f64, default: f64) -> f64 {
    safe_f64(val, default).clamp(min, max)
}

#[inline]
pub(crate) fn safe_div_f32(num: f32, denom: f32, fallback: f32) -> f32 {
    if !num.is_finite() || !denom.is_finite() || denom.abs() < 1e-6 {
        fallback
    } else {
        num / denom
    }
}

/// Bilinearly resamples a sparse GRAY8 selection surface from `src_doc_size` to `dst_doc_size`,
/// allocating only the tight destination bounding box (never a full-document buffer).
pub(super) fn resample_gray8_selection_surface(
    src: &Surface,
    src_doc_size: (u32, u32),
    dst_doc_size: (u32, u32),
) -> Option<Surface> {
    let sb = src.content_bounds();
    if sb.is_empty() {
        return None;
    }
    let src_doc_w = src_doc_size.0.max(1);
    let src_doc_h = src_doc_size.1.max(1);
    let dst_doc_w = dst_doc_size.0.max(1);
    let dst_doc_h = dst_doc_size.1.max(1);

    let sx = dst_doc_w as f32 / src_doc_w as f32;
    let sy = dst_doc_h as f32 / src_doc_h as f32;
    let inv_sx = src_doc_w as f32 / dst_doc_w as f32;
    let inv_sy = src_doc_h as f32 / dst_doc_h as f32;

    let dx0 = ((sb.x0 as f32 * sx).floor() as i32).clamp(0, dst_doc_w as i32);
    let dy0 = ((sb.y0 as f32 * sy).floor() as i32).clamp(0, dst_doc_h as i32);
    let dx1 = ((sb.x1 as f32 * sx).ceil() as i32).clamp(dx0, dst_doc_w as i32);
    let dy1 = ((sb.y1 as f32 * sy).ceil() as i32).clamp(dy0, dst_doc_h as i32);
    let target_bbox = Rect::new(dx0, dy0, dx1, dy1);
    if target_bbox.is_empty() {
        return None;
    }

    let sw = sb.width() as usize;
    let sh = sb.height() as usize;
    let sbuf = src.read_region(sb);
    if sbuf.len() < sw.saturating_mul(sh) {
        return None;
    }

    let dw = target_bbox.width() as usize;
    let dh = target_bbox.height() as usize;
    let mut dbuf = vec![0.0f32; dw.saturating_mul(dh)];
    let max_x = sw.saturating_sub(1);
    let max_y = sh.saturating_sub(1);

    for y in 0..dh {
        let fy = ((dy0 + y as i32) as f32 + 0.5) * inv_sy - 0.5 - sb.y0 as f32;
        let y0 = (fy.floor() as i32).clamp(0, max_y as i32) as usize;
        let y1 = (y0 + 1).min(max_y);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        let row0 = y0 * sw;
        let row1 = y1 * sw;
        let drow = y * dw;
        for x in 0..dw {
            let fx = ((dx0 + x as i32) as f32 + 0.5) * inv_sx - 0.5 - sb.x0 as f32;
            let x0 = (fx.floor() as i32).clamp(0, max_x as i32) as usize;
            let x1 = (x0 + 1).min(max_x);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            let v00 = sbuf[row0 + x0];
            let v10 = sbuf[row0 + x1];
            let v01 = sbuf[row1 + x0];
            let v11 = sbuf[row1 + x1];
            let top = v00 + (v10 - v00) * tx;
            let bot = v01 + (v11 - v01) * tx;
            dbuf[drow + x] = (top + (bot - top) * ty).clamp(0.0, 1.0);
        }
    }

    let mut surf = Surface::new(PixelFormat::GRAY8);
    surf.write_region(target_bbox, &dbuf);
    Some(surf)
}

pub(super) fn serialize_text_char_runs_json(
    text: &str,
    runs: &[photocraft_doc::text::TextRun],
    base_size_pt: f32,
) -> String {
    if runs.len() <= 1 || text.is_empty() {
        return String::new();
    }
    let Some(base) = runs.first().map(|r| &r.style) else {
        return String::new();
    };
    let color_hex = |c: &photocraft_doc::Color| -> String {
        let r = (c.c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (c.c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (c.c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{r:02X}{g:02X}{b:02X}")
    };
    let norm_scale = |v: f32| -> f32 { if v <= 5.0 { v * 100.0 } else { v } };
    let base_pt = base_size_pt.max(0.5);
    let base_hs = norm_scale(base.horizontal_scale);
    let base_vs = norm_scale(base.vertical_scale);
    let base_bold = base.weight >= 600 || base.faux_bold;
    let base_italic = base.italic || base.faux_italic;

    let mut out: Vec<Value> = Vec::with_capacity(runs.len());
    let mut byte_pos: usize = 0;
    let mut cp_pos: usize = 0;

    for run in runs {
        let b0 = byte_pos.min(text.len());
        let b1 = (byte_pos.saturating_add(run.len)).min(text.len());
        let slice = text.get(b0..b1).unwrap_or("");
        let cp_len = slice.chars().count();
        let start_cp = cp_pos;
        let end_cp = cp_pos + cp_len;
        byte_pos = b1;
        cp_pos = end_cp;
        if end_cp <= start_cp {
            continue;
        }
        let s = &run.style;
        let mut obj = serde_json::Map::new();
        obj.insert("start".into(), json!(start_cp));
        obj.insert("end".into(), json!(end_cp));
        obj.insert("color".into(), json!(color_hex(&s.color)));

        let sz_scale = (s.size_pt.max(0.5) / base_pt).clamp(0.4, 3.0);
        if (sz_scale - 1.0).abs() > 0.02 {
            obj.insert("sizeScale".into(), json!((sz_scale * 1000.0).round() / 1000.0));
        }
        if !s.font_family.is_empty() && s.font_family != base.font_family {
            obj.insert("font".into(), json!(s.font_family));
        }
        let r_bold = s.weight >= 600 || s.faux_bold;
        if r_bold != base_bold {
            obj.insert("bold".into(), json!(r_bold));
        }
        if s.weight != base.weight {
            obj.insert("weight".into(), json!(s.weight));
        }
        let r_italic = s.italic || s.faux_italic;
        if r_italic != base_italic {
            obj.insert("italic".into(), json!(r_italic));
        }
        if s.underline != base.underline {
            obj.insert("underline".into(), json!(s.underline));
        }
        if s.strikethrough != base.strikethrough {
            obj.insert("strikethrough".into(), json!(s.strikethrough));
        }
        if (s.tracking - base.tracking).abs() > 0.05 {
            obj.insert("tracking".into(), json!(s.tracking));
        }
        if (s.kern - base.kern).abs() > 0.05 {
            obj.insert("kerning".into(), json!(s.kern));
        }
        if (s.baseline_shift_pt - base.baseline_shift_pt).abs() > 0.05 {
            obj.insert("baselineShift".into(), json!(s.baseline_shift_pt));
        }
        let hs = norm_scale(s.horizontal_scale);
        if (hs - base_hs).abs() > 0.5 {
            obj.insert("horizontalScale".into(), json!(hs));
        }
        let vs = norm_scale(s.vertical_scale);
        if (vs - base_vs).abs() > 0.5 {
            obj.insert("verticalScale".into(), json!(vs));
        }
        if s.caps != base.caps {
            let caps_str = match s.caps {
                photocraft_doc::text::Caps::AllCaps => "allCaps",
                photocraft_doc::text::Caps::SmallCaps => "smallCaps",
                photocraft_doc::text::Caps::Normal => "normal",
            };
            obj.insert("caps".into(), json!(caps_str));
        }
        if s.baseline != base.baseline {
            let bl_str = match s.baseline {
                photocraft_doc::text::FontBaseline::Superscript => "superscript",
                photocraft_doc::text::FontBaseline::Subscript => "subscript",
                photocraft_doc::text::FontBaseline::Normal => "normal",
            };
            obj.insert("baseline".into(), json!(bl_str));
        }
        if obj.len() > 2 {
            out.push(Value::Object(obj));
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        Value::Array(out).to_string()
    }
}


// Shared domain helpers (moved for Rust DAG compliance)
use photocraft_paint::StrokePoint;
use super::types::StrokeSample;

pub(super) fn sample_to_json(pt: &StrokeSample) -> Value {
    let rotation = safe_f32(pt.twist, 0.0).rem_euclid(360.0);
    let time = if pt.time_ms.is_finite() && pt.time_ms >= 0.0 { pt.time_ms } else { 0.0 };
    json!({
        "x": safe_f32(pt.x, 0.0),
        "y": safe_f32(pt.y, 0.0),
        "pressure": safe_clamp_f32(pt.pressure, 0.01, 1.0, 1.0),
        "tiltX": safe_f32(pt.tilt_x, 0.0),
        "tiltY": safe_f32(pt.tilt_y, 0.0),
        "rotation": rotation,
        "time": time
    })
}


pub(super) fn sample_to_stroke_point(pt: &StrokeSample) -> StrokePoint {
    StrokePoint {
        x: safe_f32(pt.x, 0.0) as f64,
        y: safe_f32(pt.y, 0.0) as f64,
        pressure: safe_clamp_f32(pt.pressure, 0.01, 1.0, 1.0),
        tilt_x: safe_f32(pt.tilt_x, 0.0),
        tilt_y: safe_f32(pt.tilt_y, 0.0),
        rotation: safe_f32(pt.twist, 0.0).rem_euclid(360.0),
        time: if pt.time_ms.is_finite() && pt.time_ms >= 0.0 { pt.time_ms } else { 0.0 },
        ..Default::default()
    }
}


pub(super) fn transform_stroke_points_json(
    points_json: &[Value],
    cx: f64,
    cy: f64,
    angle_rad: f64,
    mirror_axis_rad: Option<f64>,
) -> Vec<Value> {
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let mirror_dir = mirror_axis_rad.map(|a| (a.cos(), a.sin()));
    points_json
        .iter()
        .map(|v| {
            let mut arr = match v.as_array() {
                Some(a) if a.len() >= 2 => a.clone(),
                _ => return v.clone(),
            };
            let x0 = arr[0].as_f64().unwrap_or(0.0);
            let y0 = arr[1].as_f64().unwrap_or(0.0);
            let mut dx = x0 - cx;
            let mut dy = y0 - cy;
            if let Some((ux, uy)) = mirror_dir {
                let along = dx * ux + dy * uy;
                dx = 2.0 * along * ux - dx;
                dy = 2.0 * along * uy - dy;
            }
            let rx = cx + dx * cos_a - dy * sin_a;
            let ry = cy + dx * sin_a + dy * cos_a;
            arr[0] = json!(rx);
            arr[1] = json!(ry);
            Value::Array(arr)
        })
        .collect()
}


pub(super) fn apply_text_paragraph_and_runs_locked(
    session: &mut Session,
    layer_id: u64,
    doc_w: f32,
    doc_h: f32,
    anchor_x: f32,
    anchor_y: f32,
    align: &str,
    base_size_pt: f32,
    scale: f32,
    extras: &TextProExtras,
) -> Result<(), EngineError> {
    let sc = scale.max(0.05);
    let safe_doc_w = if doc_w.is_finite() && doc_w > 0.0 {
        doc_w
    } else {
        return Err(EngineError::InvalidParams { detail: "Geçersiz belge genişliği".into() });
    };
    let safe_doc_h = if doc_h.is_finite() && doc_h > 0.0 {
        doc_h
    } else {
        return Err(EngineError::InvalidParams { detail: "Geçersiz belge yüksekliği".into() });
    };
    let safe_ax = if anchor_x.is_finite() { anchor_x } else { safe_doc_w * 0.5 };
    let safe_ay = if anchor_y.is_finite() { anchor_y } else { safe_doc_h * 0.5 };
    let safe_pt = if base_size_pt.is_finite() && base_size_pt > 0.0 { base_size_pt } else { 32.0 };
    let safe_norm = if extras.box_width_norm.is_finite() { extras.box_width_norm } else { 0.0 };

    // 1. Real upstream Paragraph Box when box_width_norm >= 0.05, or revert Box -> Point when < 0.05
    if safe_norm >= 0.05 {
        let dpi = session
            .active()
            .map(|ds| {
                let d = ds.doc().resolution_dpi;
                if d.is_finite() && d >= 1.0 { d } else { 72.0 }
            })
            .unwrap_or(72.0);
        let glyph_px = (safe_pt * dpi / 72.0).max(safe_pt);
        let box_w = (safe_doc_w * safe_norm.clamp(0.05, 0.98))
            .max(glyph_px * 2.5)
            .max(32.0)
            .min(safe_doc_w);
        let box_h = (safe_doc_h * 0.85).max(glyph_px * 2.0).min(safe_doc_h);
        let bx = match align {
            "left" | "justify" => safe_ax,
            "right" | "justifyRight" => safe_ax - box_w,
            _ => safe_ax - box_w * 0.5,
        };
        let by = (safe_ay - glyph_px * 1.1).clamp(0.0, (safe_doc_h - glyph_px * 1.5).max(0.0));
        session
            .execute(
                "type.edit",
                json!({
                    "layer": layer_id,
                    "box": [bx as f64, by as f64, box_w as f64, box_h as f64]
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    } else {
        let is_box = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .map(|l| matches!(&l.content, LayerContent::Text(t) if matches!(t.shape, photocraft_doc::text::TextShape::Box { .. })))
            .unwrap_or(false);
        if is_box {
            session
                .execute("type.convertToPointText", json!({ "layer": layer_id }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
    }

    // 2. ParagraphStyle via upstream type.setStyle
    let dir_str = match extras.direction.as_str() {
        "ltr" => "ltr",
        "rtl" => "rtl",
        _ => "auto",
    };
    let has_para = extras.first_line_indent > 0.05
        || extras.start_indent > 0.05
        || extras.end_indent > 0.05
        || extras.space_before > 0.05
        || extras.space_after > 0.05
        || dir_str != "auto"
        || extras.hyphenate
        || matches!(align, "justify" | "justifyCenter" | "justifyRight" | "justifyAll");
    if has_para {
        session
            .execute(
                "type.setStyle",
                json!({
                    "layer": layer_id,
                    "align": normalize_text_align(align),
                    "firstLineIndent": (extras.first_line_indent * sc).clamp(0.0, 200.0) as f64,
                    "startIndent": (extras.start_indent * sc).clamp(0.0, 200.0) as f64,
                    "endIndent": (extras.end_indent * sc).clamp(0.0, 200.0) as f64,
                    "spaceBefore": (extras.space_before * sc).clamp(0.0, 200.0) as f64,
                    "spaceAfter": (extras.space_after * sc).clamp(0.0, 200.0) as f64,
                    "direction": dir_str,
                    "hyphenate": extras.hyphenate
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }

    // 4. Pro Character Typography (weight, fauxBold/Italic, baseline, kerning, Variable Font axes)
    let is_text_layer = session
        .active()
        .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
        .map(|l| matches!(l.content, LayerContent::Text(_)))
        .unwrap_or(false);
    if is_text_layer {
        let mut char_map = serde_json::Map::new();
        char_map.insert("layer".into(), json!(layer_id));
        let mut has_char_pro = false;
        if extras.weight >= 100 && extras.weight <= 900 {
            char_map.insert("weight".into(), json!(extras.weight));
            has_char_pro = true;
        }
        let (cur_faux_bold, cur_faux_italic) = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .and_then(|l| match &l.content {
                LayerContent::Text(t) => t.char_runs().first().map(|r| (r.style.faux_bold, r.style.faux_italic)),
                _ => None,
            })
            .unwrap_or((false, false));
        if extras.faux_bold {
            char_map.insert("fauxBold".into(), json!(true));
            has_char_pro = true;
        } else if cur_faux_bold {
            char_map.insert("fauxBold".into(), json!(false));
            has_char_pro = true;
        }
        if extras.faux_italic {
            char_map.insert("fauxItalic".into(), json!(true));
            has_char_pro = true;
        } else if cur_faux_italic {
            char_map.insert("fauxItalic".into(), json!(false));
            has_char_pro = true;
        }
        let bl_str = match extras.baseline_mode.as_str() {
            "superscript" => "superscript",
            "subscript" => "subscript",
            _ => "normal",
        };
        if bl_str != "normal" {
            char_map.insert("baseline".into(), json!(bl_str));
            has_char_pro = true;
        } else {
            let cur_non_normal = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => t.char_runs().first().map(|r| r.style.baseline != photocraft_doc::text::FontBaseline::Normal),
                    _ => None,
                })
                .unwrap_or(false);
            if cur_non_normal {
                char_map.insert("baseline".into(), json!("normal"));
                has_char_pro = true;
            }
        }
        let kern_str = match extras.kerning_mode.as_str() {
            "optical" => "optical",
            "off" => "off",
            _ => "metrics",
        };
        if kern_str != "metrics" {
            char_map.insert("kerning".into(), json!(kern_str));
            has_char_pro = true;
        } else {
            let cur_non_metrics = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => t.char_runs().first().map(|r| r.style.kerning != photocraft_doc::text::Kerning::Metrics),
                    _ => None,
                })
                .unwrap_or(false);
            if cur_non_metrics {
                char_map.insert("kerning".into(), json!("metrics"));
                has_char_pro = true;
            }
        }
        let trimmed_var = extras.variations_json.trim();
        if trimmed_var.starts_with('{') && trimmed_var.len() > 2 {
            if let Ok(Value::Object(raw_vars)) = serde_json::from_str::<Value>(trimmed_var) {
                let mut clean_vars = serde_json::Map::new();
                for (k, v) in raw_vars {
                    if let Some(num) = v.as_f64().filter(|x| x.is_finite()) {
                        clean_vars.insert(k, json!(num));
                    }
                }
                if !clean_vars.is_empty() {
                    char_map.insert("variations".into(), Value::Object(clean_vars));
                    has_char_pro = true;
                }
            }
        }
        if has_char_pro {
            session
                .execute("type.setStyle", Value::Object(char_map))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        // 5. Upstream Anti-Alias mode (type.antiAlias.*)
        let aa_cmd = match extras.anti_alias.as_str() {
            "none" => "type.antiAlias.none",
            "sharp" => "type.antiAlias.sharp",
            "crisp" => "type.antiAlias.crisp",
            "strong" => "type.antiAlias.strong",
            "windowsLcd" => "type.antiAlias.windowsLcd",
            "windows" => "type.antiAlias.windows",
            _ => "type.antiAlias.smooth",
        };
        let aa_is_default = aa_cmd == "type.antiAlias.smooth";
        let cur_non_smooth = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .and_then(|l| match &l.content {
                LayerContent::Text(t) => Some(t.antialias != photocraft_doc::text::AntiAlias::Smooth),
                _ => None,
            })
            .unwrap_or(false);
        if !aa_is_default || cur_non_smooth {
            session
                .execute(aa_cmd, json!({ "layer": layer_id }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
    }
    // 3. Per-range Rich Text Runs via upstream type.edit {"runs": [...]}
    let trimmed_runs = extras.runs_json.trim();
    if trimmed_runs.starts_with('[') && trimmed_runs.len() > 2 {
        if let Ok(Value::Array(raw_runs)) = serde_json::from_str::<Value>(trimmed_runs) {
            let char_len = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => Some(t.text.chars().count()),
                    _ => None,
                })
                .unwrap_or(0);
            if char_len > 0 {
                let mut out_runs: Vec<Value> = Vec::new();
                for r in raw_runs {
                    let Some(obj) = r.as_object() else { continue };
                    let s_idx = obj.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let e_idx = obj.get("end").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let s_clamped = s_idx.min(char_len);
                    let e_clamped = e_idx.min(char_len);
                    if e_clamped <= s_clamped {
                        continue;
                    }
                    let mut entry = serde_json::Map::new();
                    entry.insert("start".into(), json!(s_clamped as u64));
                    entry.insert("end".into(), json!(e_clamped as u64));
                    if let Some(c) = obj.get("color").and_then(Value::as_str).filter(|c| !c.is_empty()) {
                        entry.insert("color".into(), json!(c));
                    }
                    if let Some(sz) = obj.get("size").and_then(Value::as_f64) {
                        entry.insert("size".into(), json!((sz * sc as f64).clamp(1.0, 1296.0)));
                    } else if let Some(sz_sc) = obj.get("sizeScale").and_then(Value::as_f64) {
                        let pt = (base_size_pt as f64 * sz_sc.clamp(0.4, 3.0)).clamp(1.0, 1296.0);
                        entry.insert("size".into(), json!(pt));
                    }
                    if let Some(fnt) = obj.get("font").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        entry.insert("font".into(), json!(fnt));
                    }
                    if let Some(w) = obj.get("weight").and_then(Value::as_u64) {
                        entry.insert("weight".into(), json!(w.clamp(100, 900)));
                        entry.insert("fauxBold".into(), json!(w >= 600));
                    } else if let Some(b) = obj.get("bold").and_then(Value::as_bool) {
                        entry.insert("weight".into(), json!(if b { 700 } else { 400 }));
                        entry.insert("fauxBold".into(), json!(b));
                    }
                    if let Some(it) = obj.get("italic").and_then(Value::as_bool) {
                        entry.insert("italic".into(), json!(it));
                        entry.insert("fauxItalic".into(), json!(it));
                    }
                    if let Some(ul) = obj.get("underline").and_then(Value::as_bool) {
                        entry.insert("underline".into(), json!(ul));
                    }
                    if let Some(st) = obj.get("strikethrough").and_then(Value::as_bool) {
                        entry.insert("strikethrough".into(), json!(st));
                    }
                    if let Some(trk) = obj.get("tracking").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("tracking".into(), json!(trk.clamp(-200.0, 500.0)));
                    }
                    if let Some(krn) = obj.get("kerning").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("kerning".into(), json!(krn.clamp(-500.0, 500.0)));
                    } else if let Some(kstr) = obj.get("kerning").and_then(Value::as_str).filter(|s| matches!(*s, "metrics" | "optical" | "off")) {
                        entry.insert("kerning".into(), json!(kstr));
                    }
                    if let Some(bs) = obj.get("baselineShift").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("baselineShift".into(), json!(bs.clamp(-100.0, 100.0)));
                    }
                    if let Some(hs) = obj.get("horizontalScale").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("horizontalScale".into(), json!(hs.clamp(25.0, 300.0)));
                    }
                    if let Some(vs) = obj.get("verticalScale").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("verticalScale".into(), json!(vs.clamp(25.0, 300.0)));
                    }
                    if let Some(caps) = obj.get("caps").and_then(Value::as_str).filter(|s| matches!(*s, "normal" | "allCaps" | "smallCaps")) {
                        entry.insert("caps".into(), json!(caps));
                    }
                    if let Some(bl) = obj.get("baseline").and_then(Value::as_str).filter(|s| matches!(*s, "normal" | "superscript" | "subscript")) {
                        entry.insert("baseline".into(), json!(bl));
                    }
                    if entry.len() > 2 {
                        out_runs.push(Value::Object(entry));
                    }
                }
                if !out_runs.is_empty() {
                    session
                        .execute(
                            "type.edit",
                            json!({
                                "layer": layer_id,
                                "runs": out_runs
                            }),
                        )
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                }
            }
        }
    }

    Ok(())
}


pub(super) fn center_align_point_text_layer_if_needed(
    session: &mut Session,
    lid: u64,
    target_cx: f32,
    target_cy: f32,
    align_str: &str,
) {
    if align_str != "center" {
        return;
    }
    let delta_opt = session.active().and_then(|ds| {
        let layer = ds.doc().layer(LayerId(lid))?;
        let is_point = matches!(
            &layer.content,
            LayerContent::Text(t) if matches!(t.shape, photocraft_doc::text::TextShape::Point)
        );
        if !is_point {
            return None;
        }
        let b = exact_layer_bounds_locked(ds.doc(), layer)?;
        if b.is_empty() {
            return None;
        }
        let real_cx = ((b.x0 + b.x1) as f32) * 0.5;
        let real_cy = ((b.y0 + b.y1) as f32) * 0.5;
        let dx = target_cx - real_cx;
        let dy = target_cy - real_cy;
        if dx.abs() > 1.0 || dy.abs() > 1.0 { Some((dx, dy)) } else { None }
    });
    if let Some((dx, dy)) = delta_opt {
        session.set_active_layer(Some(LayerId(lid)));
        let _ = session.execute(
            "edit.transform",
            json!({
                "dx": dx as f64,
                "dy": dy as f64,
                "scaleX": 100.0,
                "scaleY": 100.0,
                "rotate": 0.0,
                "interpolation": "bicubic"
            }),
        );
    }
}


pub(super) fn normalize_text_align(align: &str) -> &'static str {
    match align {
        "left" => "left",
        "right" => "right",
        "center" => "center",
        "justify" => "justify",
        "justifyCenter" => "justifyCenter",
        "justifyRight" => "justifyRight",
        "justifyAll" => "justifyAll",
        _ => "center",
    }
}


pub(super) fn active_vector_target_is_shape_layer(session: &Session) -> bool {
    session
        .active()
        .and_then(|ds| {
            let aid = ds.active_layer()?;
            let layer = ds.doc().layers.iter().find(|l| l.id == aid)?;
            Some(matches!(layer.content, LayerContent::Shape(_)))
        })
        .unwrap_or(false)
}



pub(super) fn build_shape_params(
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    fill_hex: &str,
    stroke_hex: &str,
    stroke_width: f32,
    corner_radius: f32,
    sides: u32,
) -> Value {
    let min_x = x0.min(x1) as f64;
    let min_y = y0.min(y1) as f64;
    let w = (x1 - x0).abs().max(4.0) as f64;
    let h = (y1 - y0).abs().max(4.0) as f64;
    let mut obj = serde_json::Map::new();
    obj.insert("kind".into(), json!(kind));
    if kind == "line" {
        obj.insert("from".into(), json!([x0 as f64, y0 as f64]));
        obj.insert("to".into(), json!([x1 as f64, y1 as f64]));
        obj.insert("weight".into(), json!(stroke_width.clamp(1.0, 200.0) as f64));
        let col = if !stroke_hex.trim().is_empty() { stroke_hex } else if !fill_hex.trim().is_empty() { fill_hex } else { "#FFFFFF" };
        obj.insert("fill".into(), json!(col));
        obj.insert("stroke".into(), json!({ "color": col, "width": stroke_width.clamp(1.0, 200.0) as f64, "opacity": 100.0 }));
    } else {
        obj.insert("rect".into(), json!([min_x, min_y, w, h]));
        if kind == "roundedRect" {
            obj.insert("radius".into(), json!(corner_radius.clamp(0.0, 400.0) as f64));
        }
        if kind == "polygon" || kind == "star" {
            obj.insert("sides".into(), json!(sides.clamp(3, 12)));
        }
        if fill_hex.trim().is_empty() {
            obj.insert("fill".into(), Value::Null);
        } else {
            obj.insert("fill".into(), json!(fill_hex));
        }
        if stroke_width > 0.5 && !stroke_hex.trim().is_empty() {
            obj.insert(
                "stroke".into(),
                json!({
                    "color": stroke_hex,
                    "width": stroke_width.clamp(1.0, 200.0) as f64,
                    "opacity": 100.0
                }),
            );
        } else {
            obj.insert("stroke".into(), Value::Null);
        }
    }
    Value::Object(obj)
}


pub(super) fn offset_path_knots(path: &photocraft_doc::Path, offset_px: f64) -> photocraft_doc::Path {
    let mut out = path.clone();
    for sp in &mut out.subpaths {
        let n = sp.knots.len();
        if n < 2 {
            continue;
        }
        // Compute signed area for winding sign (so positive offset expands outward)
        let mut area2 = 0.0f64;
        for i in 0..n {
            let p0 = sp.knots[i].anchor;
            let p1 = sp.knots[(i + 1) % n].anchor;
            area2 += p0.x * p1.y - p1.x * p0.y;
        }
        let wind_sign = if area2 >= 0.0 { 1.0 } else { -1.0 };
        let orig_knots = sp.knots.clone();
        for i in 0..n {
            let prev = if i == 0 {
                if sp.closed { orig_knots[n - 1].anchor } else { orig_knots[0].anchor }
            } else {
                orig_knots[i - 1].anchor
            };
            let cur = orig_knots[i].anchor;
            let next = if i + 1 == n {
                if sp.closed { orig_knots[0].anchor } else { orig_knots[n - 1].anchor }
            } else {
                orig_knots[i + 1].anchor
            };
            let (e1x, e1y) = (cur.x - prev.x, cur.y - prev.y);
            let (e2x, e2y) = (next.x - cur.x, next.y - cur.y);
            let l1 = (e1x * e1x + e1y * e1y).sqrt();
            let l2 = (e2x * e2x + e2y * e2y).sqrt();
            let n1 = if l1 > 1e-4 { (e1y / l1 * wind_sign, -e1x / l1 * wind_sign) } else { (0.0, 0.0) };
            let n2 = if l2 > 1e-4 { (e2y / l2 * wind_sign, -e2x / l2 * wind_sign) } else { (0.0, 0.0) };
            let (mut nx, mut ny) = (n1.0 + n2.0, n1.1 + n2.1);
            let nl = (nx * nx + ny * ny).sqrt();
            if nl > 1e-4 {
                nx /= nl;
                ny /= nl;
            } else if l1 > 1e-4 {
                nx = n1.0;
                ny = n1.1;
            } else if l2 > 1e-4 {
                nx = n2.0;
                ny = n2.1;
            }
            let dot = (nx * n1.0 + ny * n1.1).abs().max(0.35);
            let scale = (offset_px / dot).clamp(-offset_px.abs() * 3.0, offset_px.abs() * 3.0);
            let dx = nx * scale;
            let dy = ny * scale;
            sp.knots[i].anchor.x += dx;
            sp.knots[i].anchor.y += dy;
            sp.knots[i].in_ctrl.x += dx;
            sp.knots[i].in_ctrl.y += dy;
            sp.knots[i].out_ctrl.x += dx;
            sp.knots[i].out_ctrl.y += dy;
        }
    }
    out
}



pub(crate) fn encode_gif89a_frames(
    frames_rgba: &[Vec<u8>],
    width: u16,
    height: u16,
    delay_cs: u16,
    loop_forever: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(frames_rgba.len() * (width as usize * height as usize / 3) + 1024);
    // Header
    out.extend_from_slice(b"GIF89a");
    // Logical Screen Descriptor
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.push(0xF7); // Global color table flag=1, color res=7, sort=0, size=7 (256 colors)
    out.push(0x00); // Background color index
    out.push(0x00); // Pixel aspect ratio
    // Global Color Table (256 * 3 bytes)
    out.extend_from_slice(&build_gif_global_palette());

    // NETSCAPE2.0 looping extension
    if loop_forever {
        out.extend_from_slice(&[
            0x21, 0xFF, 0x0B,
            b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0',
            0x03, 0x01, 0x00, 0x00, // loop count 0 = infinite
            0x00,
        ]);
    }

    let w = width as usize;
    let h = height as usize;
    for frame in frames_rgba {
        // Graphic Control Extension
        out.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04]); // disposal=1 (do not dispose), no trans
        out.extend_from_slice(&delay_cs.to_le_bytes());
        out.extend_from_slice(&[0x00, 0x00]);

        // Image Descriptor
        out.push(0x2C);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.push(0x00); // no local color table

        // LZW Image Data
        let min_code_size: u8 = 8;
        out.push(min_code_size);
        let indices = quantize_rgba_to_gif_indices(frame, w, h);
        let lzw = lzw_encode_gif(&indices, min_code_size);
        for chunk in lzw.chunks(255) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        out.push(0x00); // block terminator
    }
    out.push(0x3B); // GIF trailer
    out
}



pub(super) fn build_gif_global_palette() -> Vec<u8> {
    // 6x6x6 RGB cube (216 colors) + 40 grayscale ramp = 256 colors
    let mut pal = Vec::with_capacity(256 * 3);
    for r in 0..6u8 {
        for g in 0..6u8 {
            for b in 0..6u8 {
                pal.push((r as u16 * 255 / 5) as u8);
                pal.push((g as u16 * 255 / 5) as u8);
                pal.push((b as u16 * 255 / 5) as u8);
            }
        }
    }
    for i in 0..40u8 {
        let v = (i as u16 * 255 / 39) as u8;
        pal.push(v);
        pal.push(v);
        pal.push(v);
    }
    pal
}


pub(super) fn quantize_rgba_to_gif_indices(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let n = w * h;
    let mut out = vec![0u8; n];
    for i in 0..n {
        let b = i * 4;
        if b + 3 >= rgba.len() { break; }
        let a = rgba[b + 3];
        if a < 16 {
            out[i] = 215; // white fallback for transparent background
            continue;
        }
        let r = rgba[b] as u16;
        let g = rgba[b + 1] as u16;
        let bl = rgba[b + 2] as u16;
        let ri = ((r * 5 + 127) / 255).min(5);
        let gi = ((g * 5 + 127) / 255).min(5);
        let bi = ((bl * 5 + 127) / 255).min(5);
        out[i] = (ri * 36 + gi * 6 + bi) as u8;
    }
    out
}


pub(super) fn lzw_encode_gif(indices: &[u8], min_code_size: u8) -> Vec<u8> {
    let clear_code: u16 = 1 << min_code_size;
    let eoi_code: u16 = clear_code + 1;
    let mut code_size: u8 = min_code_size + 1;
    let mut next_code: u16 = eoi_code + 1;

    let mut bytes = Vec::with_capacity(indices.len() / 2 + 64);
    let mut bit_buf: u32 = 0;
    let mut bit_cnt: u8 = 0;

    let mut emit = |code: u16, width: u8, out: &mut Vec<u8>| {
        bit_buf |= (code as u32) << bit_cnt;
        bit_cnt += width;
        while bit_cnt >= 8 {
            out.push((bit_buf & 0xFF) as u8);
            bit_buf >>= 8;
            bit_cnt -= 8;
        }
    };

    // Trie/hash table: (prefix_code, byte) -> code
    let mut dict: std::collections::HashMap<u32, u16> = std::collections::HashMap::with_capacity(4096);
    emit(clear_code, code_size, &mut bytes);

    if let Some(&first) = indices.first() {
        let mut prefix: u16 = first as u16;
        for &k in &indices[1..] {
            let key = ((prefix as u32) << 8) | (k as u32);
            if let Some(&found) = dict.get(&key) {
                prefix = found;
            } else {
                emit(prefix, code_size, &mut bytes);
                if next_code < 4096 {
                    dict.insert(key, next_code);
                    next_code += 1;
                    if next_code > (1u16 << code_size) && code_size < 12 {
                        code_size += 1;
                    }
                } else {
                    emit(clear_code, code_size, &mut bytes);
                    dict.clear();
                    code_size = min_code_size + 1;
                    next_code = eoi_code + 1;
                }
                prefix = k as u16;
            }
        }
        emit(prefix, code_size, &mut bytes);
    }

    emit(eoi_code, code_size, &mut bytes);
    if bit_cnt > 0 {
        bytes.push((bit_buf & 0xFF) as u8);
    }
    bytes
}

