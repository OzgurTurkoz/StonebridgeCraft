//! Graphite-inspired wgpu 30 analytical GPU brush pipeline with lazy initialization
//! and automatic CPU fallback when `R16Float` / `Rgba16Float` is unsupported.

use bytemuck::{Pod, Zeroable};

use super::gpu_kernel::{
    hardness_cache_key, KernelLutCache, LUT_SIZE, LUT_T_MAX, LUT_V_MAX, RIDGE_GAIN, RIDGE_NORM,
    SIGMA_PER_DIAMETER,
};

pub const BRUSH_SCATTER_WGSL: &str = include_str!("shaders/brush_scatter.wgsl");
pub const BRUSH_RESOLVE_WGSL: &str = include_str!("shaders/brush_resolve.wgsl");

/// GPU instance record for a single analytical brush stroke segment.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GpuBrushSegment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub sigma: f32,
    pub weight: f32,
    pub _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ScatterUniforms {
    canvas_size: [f32; 2],
    lut_v_max: f32,
    lut_t_max: f32,
    support_radius: f32,
    radius_scale: f32,
    exponent: f32,
    _pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResolveUniforms {
    color: [f32; 4],
    ridge_gain: f32,
    ridge_norm: f32,
    alpha_lock: f32,
    _pad: f32,
}

/// Criteria for deciding whether a brush stroke should use the analytical GPU path
/// or stay on the existing CPU `photocraft-paint` engine (36 presets, wet/dry, ABR, mixer).
#[derive(Clone, Copy, Debug, Default)]
pub struct GpuBrushEligibility {
    pub is_round_analytical: bool,
    pub has_custom_tip: bool,
    pub has_texture: bool,
    pub has_scatter: bool,
    pub has_dual_brush: bool,
    pub is_mixer_or_wet: bool,
    pub is_eraser_or_mask: bool,
}

/// Returns `true` only when the stroke is a pure round analytical brush with no
/// custom ABR tip, texture, scatter, dual brush, wet/mixer, or mask/eraser override.
pub fn is_gpu_analytical_eligible(e: &GpuBrushEligibility) -> bool {
    e.is_round_analytical
        && !e.has_custom_tip
        && !e.has_texture
        && !e.has_scatter
        && !e.has_dual_brush
        && !e.is_mixer_or_wet
        && !e.is_eraser_or_mask
}

/// Converts `(xy, pressure)` stroke samples into GPU-ready `GpuBrushSegment` records.
pub fn stroke_samples_to_segments(
    points: &[([f32; 2], f32)],
    base_diameter: f32,
    flow: f32,
    use_pressure_size: bool,
    min_size_ratio: f32,
) -> Vec<GpuBrushSegment> {
    if points.is_empty() {
        return Vec::new();
    }
    let diam = base_diameter.clamp(1.0, 600.0);
    let weight = flow.clamp(0.01, 1.0);
    let min_ratio = min_size_ratio.clamp(0.0, 1.0);
    let eff_sigma = |p_avg: f32| -> f32 {
        let p_eff = if use_pressure_size {
            min_ratio + (1.0 - min_ratio) * p_avg.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let eff_diam = (diam * p_eff).max(0.5);
        (eff_diam * SIGMA_PER_DIAMETER).max(0.25)
    };
    if points.len() == 1 {
        let (p, pressure) = points[0];
        let sigma = eff_sigma(pressure);
        return vec![GpuBrushSegment {
            a: p,
            b: p,
            sigma,
            weight,
            _pad: [0.0, 0.0],
        }];
    }
    let mut segs = Vec::with_capacity(points.len() - 1);
    for pair in points.windows(2) {
        let (a, pa) = pair[0];
        let (b, pb) = pair[1];
        let p_avg = 0.5 * (pa.clamp(0.0, 1.0) + pb.clamp(0.0, 1.0));
        let sigma = eff_sigma(p_avg);
        segs.push(GpuBrushSegment {
            a,
            b,
            sigma,
            weight,
            _pad: [0.0, 0.0],
        });
    }
    segs
}


/// Active live analytical GPU stroke overlay state shared between `EngineCore` and `VulkanRenderer`.
#[derive(Clone, Debug)]
pub struct ActiveGpuStrokeOverlay {
    pub segments: Vec<GpuBrushSegment>,
    pub color_rgba: [f32; 4],
    pub diameter_px: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub use_pressure_size: bool,
    pub min_size_ratio: f32,
    pub last_point: Option<([f32; 2], f32)>,
}

/// IEC 61966-2-1 sRGB to linear light transfer function.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Parses `#RRGGBB` or `#AARRGGBB` hex string into normalized linear RGBA `[0.0, 1.0]`.
pub fn parse_hex_rgba(hex: &str, opacity: f32) -> [f32; 4] {
    let clean = hex.trim().trim_start_matches('#');
    let (r, g, b) = if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        (r, g, b)
    } else if clean.len() == 8 {
        let r = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[6..8], 16).unwrap_or(255);
        (r, g, b)
    } else {
        (255, 255, 255)
    };
    [
        srgb_to_linear(r as f32 / 255.0),
        srgb_to_linear(g as f32 / 255.0),
        srgb_to_linear(b as f32 / 255.0),
        opacity.clamp(0.01, 1.0),
    ]
}

impl ActiveGpuStrokeOverlay {
    pub fn begin(
        first_xy: [f32; 2],
        first_pressure: f32,
        color_hex: &str,
        diameter_px: f32,
        hardness: f32,
        opacity: f32,
        flow: f32,
        use_pressure_size: bool,
        min_size_ratio: f32,
    ) -> Self {
        let first_pt = (first_xy, first_pressure.clamp(0.05, 1.0));
        let min_ratio = min_size_ratio.clamp(0.0, 1.0);
        let segments = stroke_samples_to_segments(
            &[first_pt],
            diameter_px,
            flow,
            use_pressure_size,
            min_ratio,
        );
        Self {
            segments,
            color_rgba: parse_hex_rgba(color_hex, opacity),
            diameter_px: diameter_px.clamp(1.0, 600.0),
            hardness: hardness.clamp(0.0, 1.0),
            opacity: opacity.clamp(0.01, 1.0),
            use_pressure_size,
            min_size_ratio: min_ratio,
            last_point: Some(first_pt),
        }
    }

    pub fn push_samples(&mut self, samples: &[([f32; 2], f32)], flow: f32) {
        if samples.is_empty() {
            return;
        }
        let mut chain = Vec::with_capacity(samples.len() + 1);
        if let Some(prev) = self.last_point {
            chain.push(prev);
        }
        chain.extend_from_slice(samples);
        let new_segs = stroke_samples_to_segments(
            &chain,
            self.diameter_px,
            flow,
            self.use_pressure_size,
            self.min_size_ratio,
        );
        self.segments.extend(new_segs);
        self.last_point = samples.last().copied();
    }

    pub fn shifted_segments(&self, ox: f32, oy: f32) -> Vec<GpuBrushSegment> {
        self.segments
            .iter()
            .map(|s| GpuBrushSegment {
                a: [s.a[0] - ox, s.a[1] - oy],
                b: [s.b[0] - ox, s.b[1] - oy],
                sigma: s.sigma,
                weight: s.weight,
                _pad: [0.0, 0.0],
            })
            .collect()
    }
}

/// Lazy-initialized `wgpu` 30 analytical GPU brush pipeline (Scatter -> Resolve).
pub struct GpuBrushPipeline {
    scatter_pipeline: wgpu::RenderPipeline,
    scatter_bgl: wgpu::BindGroupLayout,
    resolve_pipeline: wgpu::RenderPipeline,
    resolve_bgl: wgpu::BindGroupLayout,
    lut_texture: wgpu::Texture,
    lut_sampler: wgpu::Sampler,
    accum_sampler: wgpu::Sampler,
    scatter_uniform_buf: wgpu::Buffer,
    resolve_uniform_buf: wgpu::Buffer,
    lut_cache: KernelLutCache,
    uploaded_hardness_key: Option<u16>,
    accum_texture: Option<wgpu::Texture>,
    accum_size: (u32, u32),
    seg_ring: [Option<(wgpu::Buffer, u64)>; 3],
    seg_ring_idx: usize,
}

impl GpuBrushPipeline {
    /// Checks whether the adapter supports `R16Float` / `Rgba16Float` renderable textures.
    pub fn supported(adapter: &wgpu::Adapter) -> bool {
        let r16 = adapter.get_texture_format_features(wgpu::TextureFormat::R16Float);
        let rgba16 = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        r16.allowed_usages.contains(wgpu::TextureUsages::TEXTURE_BINDING)
            && rgba16.allowed_usages.contains(
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
    }

    pub fn try_new(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let scatter_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paint_pro_brush_scatter_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BRUSH_SCATTER_WGSL.into()),
        });
        let resolve_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paint_pro_brush_resolve_wgsl"),
            source: wgpu::ShaderSource::Wgsl(BRUSH_RESOLVE_WGSL.into()),
        });

        let scatter_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("paint_pro_scatter_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let scatter_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("paint_pro_scatter_pl"),
            bind_group_layouts: &[Some(&scatter_bgl)],
            immediate_size: 0,
        });

        let scatter_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("paint_pro_scatter_pipeline"),
            layout: Some(&scatter_pl),
            vertex: wgpu::VertexState {
                module: &scatter_mod,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &scatter_mod,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Max,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let resolve_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("paint_pro_resolve_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let resolve_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("paint_pro_resolve_pl"),
            bind_group_layouts: &[Some(&resolve_bgl)],
            immediate_size: 0,
        });

        let resolve_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("paint_pro_resolve_pipeline"),
            layout: Some(&resolve_pl),
            vertex: wgpu::VertexState {
                module: &resolve_mod,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &resolve_mod,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let lut_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint_pro_kernel_lut_r16f"),
            size: wgpu::Extent3d {
                width: LUT_SIZE as u32,
                height: LUT_SIZE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let lut_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("paint_pro_lut_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let accum_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("paint_pro_accum_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let scatter_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint_pro_scatter_uniforms"),
            size: std::mem::size_of::<ScatterUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let resolve_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint_pro_resolve_uniforms"),
            size: std::mem::size_of::<ResolveUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            scatter_pipeline,
            scatter_bgl,
            resolve_pipeline,
            resolve_bgl,
            lut_texture,
            lut_sampler,
            accum_sampler,
            scatter_uniform_buf,
            resolve_uniform_buf,
            lut_cache: KernelLutCache::new(),
            uploaded_hardness_key: None,
            accum_texture: None,
            accum_size: (0, 0),
            seg_ring: [None, None, None],
            seg_ring_idx: 0,
        })
    }

    /// Uploads the 128x128 `R16Float` LUT for `hardness` if it differs from the last uploaded key.
    fn sync_lut(&mut self, queue: &wgpu::Queue, hardness: f32) -> (f32, f32, f32) {
        let key = hardness_cache_key(hardness);
        let (lut, _) = self.lut_cache.get_or_generate(hardness);
        let params = (
            lut.support_radius as f32,
            lut.radius_scale as f32,
            lut.exponent as f32,
        );
        if self.uploaded_hardness_key != Some(key) {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.lut_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&lut.texels_f16),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(lut.width * 2),
                    rows_per_image: Some(lut.height),
                },
                wgpu::Extent3d {
                    width: lut.width,
                    height: lut.height,
                    depth_or_array_layers: 1,
                },
            );
            self.uploaded_hardness_key = Some(key);
        }
        params
    }

    fn ensure_accum_texture(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.accum_texture.is_some() && self.accum_size == (w, h) {
            return;
        }
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint_pro_accum_rgba16f"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.accum_texture = Some(tex);
        self.accum_size = (w, h);
    }

    /// Executes Scatter -> Resolve into `target_view` for the given analytical segments.
    pub fn render_stroke(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        canvas_size: (u32, u32),
        hardness: f32,
        color_rgba: [f32; 4],
        alpha_lock: bool,
        segments: &[GpuBrushSegment],
    ) {
        if segments.is_empty() || canvas_size.0 == 0 || canvas_size.1 == 0 {
            return;
        }
        let (support_radius, radius_scale, exponent) = self.sync_lut(queue, hardness);
        self.ensure_accum_texture(device, canvas_size.0, canvas_size.1);
        let Some(accum_tex) = self.accum_texture.as_ref() else {
            return;
        };

        let scatter_u = ScatterUniforms {
            canvas_size: [canvas_size.0 as f32, canvas_size.1 as f32],
            lut_v_max: LUT_V_MAX as f32,
            lut_t_max: LUT_T_MAX as f32,
            support_radius,
            radius_scale,
            exponent,
            _pad: 0.0,
        };
        queue.write_buffer(&self.scatter_uniform_buf, 0, bytemuck::bytes_of(&scatter_u));

        let resolve_u = ResolveUniforms {
            color: color_rgba,
            ridge_gain: RIDGE_GAIN,
            ridge_norm: RIDGE_NORM,
            alpha_lock: if alpha_lock { 1.0 } else { 0.0 },
            _pad: 0.0,
        };
        queue.write_buffer(&self.resolve_uniform_buf, 0, bytemuck::bytes_of(&resolve_u));

        let seg_bytes = bytemuck::cast_slice(segments);
        let required_bytes = (seg_bytes.len() as u64).max(32);
        let slot = self.seg_ring_idx % 3;
        self.seg_ring_idx = (slot + 1) % 3;
        let needs_alloc = match &self.seg_ring[slot] {
            Some((_, cap)) => *cap < required_bytes,
            None => true,
        };
        if needs_alloc {
            let cap = required_bytes.next_power_of_two().max(4096);
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("paint_pro_segments_ring_ssbo"),
                size: cap,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.seg_ring[slot] = Some((buf, cap));
        }
        let Some((seg_buf, _)) = self.seg_ring[slot].as_ref() else {
            return;
        };
        queue.write_buffer(seg_buf, 0, seg_bytes);

        let lut_view = self.lut_texture.create_view(&Default::default());
        let accum_view = accum_tex.create_view(&Default::default());

        let scatter_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("paint_pro_scatter_bg"),
            layout: &self.scatter_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.scatter_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: seg_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&lut_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.lut_sampler),
                },
            ],
        });

        let resolve_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("paint_pro_resolve_bg"),
            layout: &self.resolve_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.resolve_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&accum_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.accum_sampler),
                },
            ],
        });

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("paint_pro_brush_enc"),
        });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("paint_pro_scatter_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &accum_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.scatter_pipeline);
            pass.set_bind_group(0, &scatter_bg, &[]);
            pass.draw(0..6, 0..segments.len() as u32);
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("paint_pro_resolve_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.resolve_pipeline);
            pass.set_bind_group(0, &resolve_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit(Some(enc.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgsl_shaders_contain_required_entry_points() {
        assert!(BRUSH_SCATTER_WGSL.contains("fn vs_main"));
        assert!(BRUSH_SCATTER_WGSL.contains("fn fs_main"));
        assert!(BRUSH_SCATTER_WGSL.contains("textureSampleLevel"));
        assert!(BRUSH_RESOLVE_WGSL.contains("fn vs_main"));
        assert!(BRUSH_RESOLVE_WGSL.contains("fn fs_main"));
        assert!(BRUSH_RESOLVE_WGSL.contains("ridge_gain"));
    }

    #[test]
    fn eligibility_only_accepts_pure_round_analytical_brush() {
        let base = GpuBrushEligibility {
            is_round_analytical: true,
            ..Default::default()
        };
        assert!(is_gpu_analytical_eligible(&base));
        assert!(!is_gpu_analytical_eligible(&GpuBrushEligibility { has_custom_tip: true, ..base }));
        assert!(!is_gpu_analytical_eligible(&GpuBrushEligibility { has_texture: true, ..base }));
        assert!(!is_gpu_analytical_eligible(&GpuBrushEligibility { has_scatter: true, ..base }));
        assert!(!is_gpu_analytical_eligible(&GpuBrushEligibility { has_dual_brush: true, ..base }));
        assert!(!is_gpu_analytical_eligible(&GpuBrushEligibility { is_mixer_or_wet: true, ..base }));
        assert!(!is_gpu_analytical_eligible(&GpuBrushEligibility { is_eraser_or_mask: true, ..base }));
    }

    #[test]
    fn stroke_samples_to_segments_builds_valid_segments() {
        let pts = [([10.0, 20.0], 0.5), ([25.0, 40.0], 1.0), ([50.0, 45.0], 0.8)];
        let segs = stroke_samples_to_segments(&pts, 40.0, 0.85, false, 1.0);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].a, [10.0, 20.0]);
        assert_eq!(segs[0].b, [25.0, 40.0]);
        assert!(segs[0].sigma > 0.0);
        assert!((segs[0].weight - 0.85).abs() < 1e-6);
    }

    #[test]
    fn fixed_diameter_ignores_capacitive_pressure_when_dynamics_off() {
        let pts = [([0.0, 0.0], 0.05), ([20.0, 0.0], 0.05)];
        let segs = stroke_samples_to_segments(&pts, 72.0, 1.0, false, 0.0);
        assert_eq!(segs.len(), 1);
        assert!((segs[0].sigma - 18.0).abs() < 1e-5, "expected sigma=18.0, got {}", segs[0].sigma);
    }

    #[test]
    fn srgb_to_linear_converts_midtone_correctly() {
        let rgba = parse_hex_rgba("#808080", 1.0);
        assert!((rgba[0] - 0.21586).abs() < 0.002, "expected ~0.2158, got {}", rgba[0]);
        assert!((rgba[1] - 0.21586).abs() < 0.002, "expected ~0.2158, got {}", rgba[1]);
        assert!((rgba[2] - 0.21586).abs() < 0.002, "expected ~0.2158, got {}", rgba[2]);
        assert!((rgba[3] - 1.0).abs() < 1e-6);
    }
}
