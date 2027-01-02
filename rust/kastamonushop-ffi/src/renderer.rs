//! Zero-copy Vulkan (GLES fallback) GPU Renderer binding `photocraft_gpu::Compositor`
//! directly to an Android `SurfaceView` (`ANativeWindow`) with incremental dirty-rect updates,
//! mobile-tuned 128 MB GPU memory budget, non-blocking cached-texture present, and 60 FPS GPU previews.

use bytemuck::{Pod, Zeroable};
use photocraft_doc::Document;
use photocraft_geom::Rect;
use photocraft_gpu::Compositor;

#[derive(Clone, Copy, Debug)]
pub struct ViewportCamera {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub rotation_rad: f32,
}

impl Default for ViewportCamera {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 0.5,
            rotation_rad: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GpuPreviewState {
    pub flip_x: bool,
    pub flip_y: bool,
    pub color_blindness_mode: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewportUniforms {
    dims: [f32; 4],
    camera: [f32; 4],
    style: [f32; 4],
    preview: [f32; 4],
    preview_flags: [f32; 4],
    sel_info: [f32; 4],
    doc_tex_window: [f32; 4],
    color_space_flags: [u32; 4],
    impasto_info: [f32; 4],
}

pub struct VulkanRenderer {
    _instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    compositor: Compositor,
    blit_pipeline: wgpu::RenderPipeline,
    blit_bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sampler_linear: wgpu::Sampler,
    cached_blit_uses_linear: bool,
    uniform_buf: wgpu::Buffer,
    doc_texture: Option<wgpu::Texture>,
    sel_texture: wgpu::Texture,
    sel_tex_size: (u32, u32),
    has_selection: bool,
    is_quick_mask: bool,
    cached_blit_bg: Option<wgpu::BindGroup>,
    doc_tex_size: (u32, u32),
    doc_tex_window_rect: Rect,
    doc_tex_window_uv: [f32; 4],
    display_doc_size: (u32, u32),
    last_rendered_gen: u64,
    last_sel_gen: u64,
    sel_upload_buf: Vec<u8>,
    overview_texture: wgpu::Texture,
    overview_tex_size: (u32, u32),
    has_overview: bool,
    last_overview_gen: u64,
    last_overview_doc_size: (u32, u32),
    overview_upload_buf: Vec<u8>,
    camera_raw_supported: bool,
    camera_raw_dev: Option<photocraft_gpu::CameraRawDevelop>,
    camera_raw_failed: bool,
    gpu_brush_supported: bool,
    gpu_brush: Option<crate::engine::paint_pro::gpu_brush::GpuBrushPipeline>,
    gpu_brush_failed: bool,
    color_space_mode: u32,
    doc_mip_levels: u32,
    mip_pipeline: wgpu::RenderPipeline,
    mip_bind_group_layout: wgpu::BindGroupLayout,
    impasto_texture: wgpu::Texture,
    impasto_tex_size: (u32, u32),
    impasto_info: [f32; 4],
    impasto_upload_buf: Vec<u8>,
    last_impasto_gen: u64,
}

impl VulkanRenderer {
    pub fn new(
        target: wgpu::SurfaceTargetUnsafe,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        photocraft_compose::set_effect_cache_budget(64 << 20);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let surface = unsafe {
            instance
                .create_surface_unsafe(target)
                .map_err(|e| format!("Failed to create wgpu surface: {e}"))?
        };

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|e| format!("No compatible Vulkan/GLES GPU adapter: {e}"))?;

        log::info!(
            "StonebridgeCraft GPU Adapter: {} ({:?})",
            adapter.get_info().name,
            adapter.get_info().backend
        );

        let camera_raw_supported = photocraft_gpu::CameraRawDevelop::supported(&adapter);
        let gpu_brush_supported = crate::engine::paint_pro::gpu_brush::GpuBrushPipeline::supported(&adapter);
        let acc_format = choose_mobile_acc_format(&adapter);
        let sampling = resolve_doc_sampling_config(acc_format, adapter.features());

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("stonebridgecraft_gpu"),
            required_features: sampling.required_features,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| format!("Failed to request GPU device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| "Surface reported zero supported formats".to_string())?;

        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or_else(|| "Surface not supported by adapter".to_string())?;
        config.format = format;
        config.present_mode = present_mode;
        config.alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);

        let mut compositor = Compositor::try_new_with_format(&device, acc_format)
            .map_err(|e| format!("Compositor init failed ({acc_format:?}): {e:?}"))?;
        // Mobile-safe GPU cache budget (128 MB instead of desktop 1+ GB) to prevent Android LMK crashes
        compositor.set_memory_budget(128 << 20);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stonebridgecraft_blit_wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
        });

        let blit_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("blit_bgl"),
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
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: sampling.can_filter_doc },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(sampling.sampler_binding_type),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: sampling.can_filter_doc },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: sampling.can_filter_doc },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: sampling.can_filter_doc },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit_pipeline_layout"),
            bind_group_layouts: &[Some(&blit_bind_group_layout)],
            immediate_size: 0,
        });

        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stonebridgecraft_blit_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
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

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("doc_nearest_sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: sampling.min_filter,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("doc_linear_proxy_sampler"),
            mag_filter: if sampling.can_filter_doc {
                wgpu::FilterMode::Linear
            } else {
                wgpu::FilterMode::Nearest
            },
            min_filter: sampling.min_filter,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let initial_uniforms = ViewportUniforms {
            dims: [config.width as f32, config.height as f32, 1.0, 1.0],
            camera: [0.0, 0.0, 1.0, 0.0],
            style: [16.0, 0.10, 0.10, 0.12],
            preview: [0.0, 0.0, 0.0, 0.0],
            preview_flags: [0.0, 0.0, 0.0, 0.0],
            sel_info: [0.0, 1.0, 1.0, 0.0],
            doc_tex_window: [0.0, 0.0, 1.0, 1.0],
            color_space_flags: [0, 0, 0, 0],
            impasto_info: [0.0, 0.0, -0.707, -0.707],
        };
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_uniforms"),
            size: std::mem::size_of::<ViewportUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform_buf, 0, bytemuck::bytes_of(&initial_uniforms));

        let sel_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stonebridgecraft_sel_mask"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &sel_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0u8],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1), rows_per_image: Some(1) },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );

        let overview_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stonebridgecraft_doc_overview"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &overview_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0u8, 0, 0, 0],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );


        let color_space_mode: u32 = match config.format {
            wgpu::TextureFormat::Rgb10a2Unorm | wgpu::TextureFormat::Rgba16Float => 1,
            _ => 0,
        };

        let mip_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("doc_mipmap_downsample_wgsl"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(
                "struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
                 @vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
                     var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -3.0), vec2<f32>(-1.0, 1.0), vec2<f32>(3.0, 1.0));
                     let c = p[i];
                     return VOut(vec4<f32>(c, 0.0, 1.0), vec2<f32>((c.x + 1.0) * 0.5, (1.0 - c.y) * 0.5));
                 }
                 @group(0) @binding(0) var src_tex: texture_2d<f32>;
                 @group(0) @binding(1) var src_smp: sampler;
                 @fragment fn fs(in: VOut) -> @location(0) vec4<f32> {
                     return textureSampleLevel(src_tex, src_smp, in.uv, 0.0);
                 }",
            )),
        });
        let mip_bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("doc_mip_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: sampling.can_filter_doc },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(sampling.sampler_binding_type),
                    count: None,
                },
            ],
        });
        let mip_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("doc_mip_pl"),
            bind_group_layouts: &[Some(&mip_bind_group_layout)],
            immediate_size: 0,
        });
        let mip_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("doc_mip_pipeline"),
            layout: Some(&mip_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &mip_shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &mip_shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: compositor.acc_format(),
                    blend: None,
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

        let impasto_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stonebridgecraft_impasto_height"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &impasto_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0u8],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1), rows_per_image: Some(1) },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );

        Ok(Self {
            _instance: instance,
            surface,
            device,
            queue,
            config,
            compositor,
            blit_pipeline,
            blit_bind_group_layout,
            sampler,
            sampler_linear,
            cached_blit_uses_linear: false,
            uniform_buf,
            doc_texture: None,
            sel_texture,
            sel_tex_size: (1, 1),
            has_selection: false,
            is_quick_mask: false,
            cached_blit_bg: None,
            doc_tex_size: (0, 0),
            doc_tex_window_rect: Rect::EMPTY,
            doc_tex_window_uv: [0.0, 0.0, 1.0, 1.0],
            display_doc_size: (1, 1),
            last_rendered_gen: 0,
            last_sel_gen: u64::MAX,
            sel_upload_buf: Vec::new(),
            overview_texture,
            overview_tex_size: (1, 1),
            has_overview: false,
            last_overview_gen: 0,
            last_overview_doc_size: (0, 0),
            overview_upload_buf: Vec::new(),
            camera_raw_supported,
            camera_raw_dev: None,
            camera_raw_failed: false,
            gpu_brush_supported,
            gpu_brush: None,
            gpu_brush_failed: false,
            color_space_mode,
            doc_mip_levels: 1,
            mip_pipeline,
            mip_bind_group_layout,
            impasto_texture,
            impasto_tex_size: (1, 1),
            impasto_info: [0.0, 0.0, -0.707, -0.707],
            impasto_upload_buf: Vec::new(),
            last_impasto_gen: 0,
        })
    }

    pub fn try_develop_camera_raw(
        &mut self,
        source: &[[f32; 4]],
        key: Option<u64>,
        size: [u32; 2],
        stages: &photocraft_algo::camera_raw::PerPixel,
    ) -> Option<Vec<[f32; 4]>> {
        if !self.camera_raw_supported || self.camera_raw_failed {
            return None;
        }
        if self.camera_raw_dev.is_none() {
            match photocraft_gpu::CameraRawDevelop::new(&self.device) {
                Ok(dev) => self.camera_raw_dev = Some(dev),
                Err(_) => {
                    self.camera_raw_failed = true;
                    return None;
                }
            }
        }
        let dev = self.camera_raw_dev.as_mut()?;
        match dev.develop(&self.device, &self.queue, None, source, key, size, stages) {
            Ok(px) => Some(px),
            Err(_) => {
                self.camera_raw_failed = true;
                None
            }
        }
    }

    /// Lazily initializes the Graphite-inspired wgpu 30 analytical GPU brush pipeline.
    /// Returns `None` on adapters without `R16Float`/`Rgba16Float` support so callers fall back to CPU.
    pub fn ensure_gpu_brush_pipeline(
        &mut self,
    ) -> Option<&mut crate::engine::paint_pro::gpu_brush::GpuBrushPipeline> {
        if !self.gpu_brush_supported || self.gpu_brush_failed {
            return None;
        }
        if self.gpu_brush.is_none() {
            match crate::engine::paint_pro::gpu_brush::GpuBrushPipeline::try_new(
                &self.device,
                self.compositor.acc_format(),
            ) {
                Ok(pipe) => self.gpu_brush = Some(pipe),
                Err(e) => {
                    log::warn!("Graphite GPU brush pipeline init failed, falling back to CPU: {e}");
                    self.gpu_brush_failed = true;
                    return None;
                }
            }
        }
        self.gpu_brush.as_mut()
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Blits the already-cached GPU `doc_texture` with updated camera/preview uniforms in <0.2ms,
    /// without touching the CPU engine (prevents UI-thread freezes/ANRs during heavy background work).
    pub fn present_cached_only(
        &mut self,
        camera: ViewportCamera,
        preview: GpuPreviewState,
    ) -> Result<(), String> {
        let Some(bind_group) = &self.cached_blit_bg else {
            return Ok(());
        };
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            other => return Err(format!("Swapchain error: {other:?}")),
        };

        let uniforms = ViewportUniforms {
            dims: [
                self.config.width as f32,
                self.config.height as f32,
                self.display_doc_size.0.max(1) as f32,
                self.display_doc_size.1.max(1) as f32,
            ],
            camera: [camera.pan_x, camera.pan_y, camera.zoom, camera.rotation_rad],
            style: [16.0, 0.10, 0.10, 0.12],
            preview: [
                0.0,
                0.0,
                if preview.flip_x { 1.0 } else { 0.0 },
                if preview.flip_y { 1.0 } else { 0.0 },
            ],
            preview_flags: [preview.color_blindness_mode as f32, if self.has_overview { 1.0 } else { 0.0 }, self.impasto_tex_size.0 as f32, self.impasto_tex_size.1 as f32],
            sel_info: [
                if self.has_selection { 1.0 } else { 0.0 },
                self.sel_tex_size.0 as f32,
                self.sel_tex_size.1 as f32,
                if self.is_quick_mask { 1.0 } else { 0.0 },
            ],
            doc_tex_window: self.doc_tex_window_uv,
            color_space_flags: [self.color_space_mode, self.doc_mip_levels.saturating_sub(1), 0, 0],
            impasto_info: self.impasto_info,
        };
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let swap_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("stonebridgecraft_present"),
            });
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("stonebridgecraft_blit_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swap_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.10,
                            g: 0.10,
                            b: 0.12,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rpass.set_pipeline(&self.blit_pipeline);
            rpass.set_bind_group(0, bind_group, &[]);
            rpass.draw(0..3, 0..1);
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        Ok(())
    }

    pub fn render_frame(
        &mut self,
        doc: &Document,
        sel_doc: &Document,
        display_size: (u32, u32),
        generation: u64,
        sel_generation: u64,
        force_full: bool,
        dirty_rect: Option<Rect>,
        camera: ViewportCamera,
        preview: GpuPreviewState,
        gpu_overlay: Option<&crate::engine::paint_pro::gpu_brush::ActiveGpuStrokeOverlay>,
    ) -> Result<(), String> {
        let frame_t0 = std::time::Instant::now();
        let mut gpu_upload_ms = 0.0f32;
        let doc_w = doc.size.width.max(1);
        let doc_h = doc.size.height.max(1);
        self.display_doc_size = (display_size.0.max(1), display_size.1.max(1));
        let mut need_full = force_full || self.doc_texture.is_none();
        let mut doc_updated = false;

        let max_dim = self.device.limits().max_texture_dimension_2d;
        let (tex_w, tex_h) = compute_vram_safe_doc_tex_size(
            doc_w,
            doc_h,
            max_dim,
            self.compositor.acc_format(),
            128 << 20,
        );
        let viewport_rect = if tex_w < doc_w || tex_h < doc_h {
            let zoom = camera.zoom.max(0.01);
            let c = (-camera.rotation_rad).cos();
            let s = (-camera.rotation_rad).sin();
            let p_x = -camera.pan_x;
            let p_y = -camera.pan_y;
            let center_doc_x = (p_x * c - p_y * s) / zoom + doc_w as f32 * 0.5;
            let center_doc_y = (p_x * s + p_y * c) / zoom + doc_h as f32 * 0.5;
            let cur = self.doc_tex_window_rect;
            let cur_valid = !cur.is_empty()
                && cur.width() as u32 == tex_w
                && cur.height() as u32 == tex_h
                && cur.x0 >= 0
                && cur.y0 >= 0
                && cur.x1 <= doc_w as i32
                && cur.y1 <= doc_h as i32;
            let keep_cur = if cur_valid {
                let mx = 256.0f32.min(tex_w as f32 * 0.25);
                let my = 256.0f32.min(tex_h as f32 * 0.25);
                let x_ok = (cur.x0 == 0 || center_doc_x >= cur.x0 as f32 + mx)
                    && (cur.x1 == doc_w as i32 || center_doc_x <= cur.x1 as f32 - mx);
                let y_ok = (cur.y0 == 0 || center_doc_y >= cur.y0 as f32 + my)
                    && (cur.y1 == doc_h as i32 || center_doc_y <= cur.y1 as f32 - my);
                x_ok && y_ok
            } else {
                false
            };
            if keep_cur {
                cur
            } else {
                let max_ox = doc_w.saturating_sub(tex_w) as f32;
                let max_oy = doc_h.saturating_sub(tex_h) as f32;
                let raw_ox = (center_doc_x - tex_w as f32 * 0.5).clamp(0.0, max_ox);
                let raw_oy = (center_doc_y - tex_h as f32 * 0.5).clamp(0.0, max_oy);
                let ox = ((raw_ox / 256.0).round() * 256.0).clamp(0.0, max_ox) as i32;
                let oy = ((raw_oy / 256.0).round() * 256.0).clamp(0.0, max_oy) as i32;
                Rect::new(ox, oy, ox + tex_w as i32, oy + tex_h as i32)
            }
        } else {
            Rect::new(0, 0, doc_w as i32, doc_h as i32)
        };

        if self.doc_tex_size != (tex_w, tex_h) || self.doc_texture.is_none() {
            let min_side = tex_w.min(tex_h).max(1);
            let max_mips = (32 - min_side.leading_zeros()).clamp(1, 4);
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("stonebridgecraft_doc_composite"),
                size: wgpu::Extent3d {
                    width: tex_w,
                    height: tex_h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: max_mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.compositor.acc_format(),
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.doc_texture = Some(tex);
            self.doc_tex_size = (tex_w, tex_h);
            self.doc_mip_levels = max_mips;
            self.doc_tex_window_rect = Rect::EMPTY;
            self.doc_tex_window_uv = [0.0, 0.0, 1.0, 1.0];
            self.rebuild_blit_bind_group();
            self.last_rendered_gen = 0;
            self.last_overview_gen = 0;
            self.last_overview_doc_size = (0, 0);
            need_full = true;
        }

        let window_changed = self.doc_tex_window_rect != viewport_rect;
        if self.last_rendered_gen != generation || need_full || window_changed {
            if let Some(target_tex) = &self.doc_texture {
                let region = if need_full || window_changed {
                    viewport_rect
                } else {
                    match dirty_rect {
                        Some(r) if !r.is_empty() => r.intersect(&viewport_rect),
                        _ => viewport_rect,
                    }
                };
                if !region.is_empty() {
                    let (tex_w, tex_h) = self.doc_tex_size;
                    let win_x0 = viewport_rect.x0;
                    let win_y0 = viewport_rect.y0;
                    let gpu_t0 = std::time::Instant::now();
                    match self.compositor.render(
                        &self.device,
                        &self.queue,
                        doc,
                        region,
                        |encoder, chunk| {
                            let dst_x = (chunk.rect.x0 - win_x0).max(0) as u32;
                            let dst_y = (chunk.rect.y0 - win_y0).max(0) as u32;
                            let copy_w = (chunk.rect.width() as u32)
                                .min(tex_w.saturating_sub(dst_x));
                            let copy_h = (chunk.rect.height() as u32)
                                .min(tex_h.saturating_sub(dst_y));
                            if copy_w == 0 || copy_h == 0 {
                                return;
                            }
                            encoder.copy_texture_to_texture(
                                wgpu::TexelCopyTextureInfo {
                                    texture: chunk.texture,
                                    mip_level: 0,
                                    origin: wgpu::Origin3d::ZERO,
                                    aspect: wgpu::TextureAspect::All,
                                },
                                wgpu::TexelCopyTextureInfo {
                                    texture: target_tex,
                                    mip_level: 0,
                                    origin: wgpu::Origin3d {
                                        x: dst_x,
                                        y: dst_y,
                                        z: 0,
                                    },
                                    aspect: wgpu::TextureAspect::All,
                                },
                                wgpu::Extent3d {
                                    width: copy_w,
                                    height: copy_h,
                                    depth_or_array_layers: 1,
                                },
                            );
                        },
                    ) {
                        Ok(_) => {
                            gpu_upload_ms = gpu_t0.elapsed().as_secs_f32() * 1000.0;
                            doc_updated = true;
                            self.last_rendered_gen = generation;
                            self.doc_tex_window_rect = viewport_rect;
                            self.doc_tex_window_uv = [
                                viewport_rect.x0 as f32 / doc_w as f32,
                                viewport_rect.y0 as f32 / doc_h as f32,
                                (viewport_rect.width().max(1) as f32 / doc_w as f32).max(1e-6),
                                (viewport_rect.height().max(1) as f32 / doc_h as f32).max(1e-6),
                            ];
                        }
                        Err(e) => {
                            return Err(format!("compositor render hatası: {e}"));
                        }
                    }
                } else {
                    self.last_rendered_gen = generation;
                    self.doc_tex_window_rect = viewport_rect;
                    self.doc_tex_window_uv = [
                        viewport_rect.x0 as f32 / doc_w as f32,
                        viewport_rect.y0 as f32 / doc_h as f32,
                        (viewport_rect.width().max(1) as f32 / doc_w as f32).max(1e-6),
                        (viewport_rect.height().max(1) as f32 / doc_h as f32).max(1e-6),
                    ];
                }
            }
        }
        if tex_w < doc_w || tex_h < doc_h {
            self.sync_overview_texture(doc, generation);
        } else {
            self.has_overview = false;
            self.last_overview_gen = 0;
            self.last_overview_doc_size = (0, 0);
            self.overview_upload_buf.clear();
            self.overview_upload_buf.shrink_to_fit();
        }
        if self.last_sel_gen != sel_generation {
            self.sync_selection_texture(sel_doc);
            self.last_sel_gen = sel_generation;
        }

        let want_linear = self.doc_tex_size.0 < self.display_doc_size.0
            || self.doc_tex_size.1 < self.display_doc_size.1;
        if self.cached_blit_bg.is_none() || self.cached_blit_uses_linear != want_linear {
            self.rebuild_blit_bind_group();
        }

        // v4.6.2: Single-owner doc_texture (PhotoCraft CPU LiveStroke owns live & commit).
        // GpuBrushPipeline infrastructure remains intact for Phase 5 overlay compositing.
        if doc_updated && self.doc_mip_levels > 1 { self.generate_doc_mipmaps(); }
        let _ = gpu_overlay;
        let res = self.present_cached_only(camera, preview);
        crate::engine::paint_pro::telemetry::record_frame(frame_t0.elapsed().as_secs_f32() * 1000.0, gpu_upload_ms);
        res
    }


    fn generate_doc_mipmaps(&self) {
        let Some(doc_tex) = &self.doc_texture else {
            return;
        };
        if self.doc_mip_levels <= 1 {
            return;
        }
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("doc_mipmap_gen"),
        });
        for level in 1..self.doc_mip_levels {
            let src_view = doc_tex.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level - 1,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let dst_view = doc_tex.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("doc_mip_bg"),
                layout: &self.mip_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&src_view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler_linear) },
                ],
            });
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("doc_mip_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            rpass.set_pipeline(&self.mip_pipeline);
            rpass.set_bind_group(0, &bg, &[]);
            rpass.draw(0..3, 0..1);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
    }

    pub fn sync_impasto(
        &mut self,
        impasto: &mut crate::engine::paint_pro::impasto::ImpastoSurface,
        doc_w: u32,
        doc_h: u32,
    ) {
        let cfg = impasto.config;
        let rad = cfg.light_angle_deg.to_radians();
        self.impasto_info = [
            if impasto.has_height_data() { cfg.depth } else { 0.0 },
            cfg.gloss,
            rad.cos(),
            -rad.sin(),
        ];
        if !impasto.has_height_data() || impasto.generation == self.last_impasto_gen {
            return;
        }
        let max_dim = self.device.limits().max_texture_dimension_2d.min(2048);
        let tw = doc_w.clamp(1, max_dim);
        let th = doc_h.clamp(1, max_dim);
        let need_alloc = self.impasto_tex_size != (tw, th);
        if need_alloc {
            self.impasto_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("stonebridgecraft_impasto_height"),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.impasto_tex_size = (tw, th);
            self.rebuild_blit_bind_group();
        }
        let full_rect = Rect::new(0, 0, tw as i32, th as i32);
        let upload_rect = if need_alloc {
            impasto.dirty_rect = None;
            full_rect
        } else {
            impasto.dirty_rect.take().unwrap_or(full_rect).intersect(&full_rect)
        };
        if !upload_rect.is_empty() {
            impasto.pack_height_region_r8(upload_rect, &mut self.impasto_upload_buf);
            let rw = upload_rect.width() as u32;
            let rh = upload_rect.height() as u32;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.impasto_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: upload_rect.x0 as u32, y: upload_rect.y0 as u32, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &self.impasto_upload_buf,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(rw), rows_per_image: Some(rh) },
                wgpu::Extent3d { width: rw, height: rh, depth_or_array_layers: 1 },
            );
        }
        self.last_impasto_gen = impasto.generation;
    }

    fn rebuild_blit_bind_group(&mut self) {
        let Some(doc_tex) = &self.doc_texture else {
            return;
        };
        let use_linear = self.doc_mip_levels > 1 || self.doc_tex_size.0 < self.display_doc_size.0
            || self.doc_tex_size.1 < self.display_doc_size.1;
        let active_sampler = if use_linear { &self.sampler_linear } else { &self.sampler };
        self.cached_blit_uses_linear = use_linear;
        let doc_view = doc_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sel_view = self.sel_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let overview_view = self.overview_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let impasto_view = self.impasto_texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.cached_blit_bg = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cached_blit_bg"),
            layout: &self.blit_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&doc_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(active_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&sel_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&overview_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&impasto_view),
                },
            ],
        }));
    }

    fn sync_selection_texture(&mut self, doc: &Document) {
        let (sel, is_qm) = if let Some(qm) = doc.quick_mask.as_ref() {
            (&qm.surface, true)
        } else if let Some(sel) = doc.selection.as_ref() {
            (sel, false)
        } else {
            self.has_selection = false;
            self.is_quick_mask = false;
            return;
        };
        let bounds = if is_qm {
            photocraft_geom::Rect::new(0, 0, doc.size.width as i32, doc.size.height as i32)
        } else {
            sel.content_bounds()
        };
        if bounds.is_empty() {
            self.has_selection = false;
            self.is_quick_mask = false;
            return;
        }
        self.is_quick_mask = is_qm;
        let doc_w = doc.size.width.max(1);
        let doc_h = doc.size.height.max(1);
        let max_dim = self.device.limits().max_texture_dimension_2d.min(2048);
        let scale = (max_dim as f32 / doc_w.max(doc_h) as f32).min(1.0);
        let sw = ((doc_w as f32 * scale).round() as u32).clamp(1, max_dim);
        let sh = ((doc_h as f32 * scale).round() as u32).clamp(1, max_dim);

        if self.sel_tex_size != (sw, sh) {
            self.sel_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("stonebridgecraft_sel_mask"),
                size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.sel_tex_size = (sw, sh);
            self.rebuild_blit_bind_group();
        }

        let needed = (sw as usize) * (sh as usize);
        self.sel_upload_buf.resize(needed, 0);
        self.sel_upload_buf.fill(0);
        let sx_step = doc_w as f32 / sw as f32;
        let sy_step = doc_h as f32 / sh as f32;
        for y in 0..sh {
            let dy = ((y as f32 + 0.5) * sy_step) as i32;
            if dy < bounds.y0 || dy >= bounds.y1 {
                continue;
            }
            let row = (y as usize) * (sw as usize);
            for x in 0..sw {
                let dx = ((x as f32 + 0.5) * sx_step) as i32;
                if dx < bounds.x0 || dx >= bounds.x1 {
                    continue;
                }
                let v = sel.sample_channel(dx, dy, 0);
                if v > 0.004 {
                    self.sel_upload_buf[row + x as usize] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.sel_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.sel_upload_buf,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(sw),
                rows_per_image: Some(sh),
            },
            wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
        );
        self.has_selection = true;
    }

    fn sync_overview_texture(&mut self, doc: &Document, generation: u64) {
        let doc_w = doc.size.width.max(1);
        let doc_h = doc.size.height.max(1);
        if self.has_overview
            && self.last_overview_gen == generation
            && self.last_overview_doc_size == (doc_w, doc_h)
        {
            return;
        }
        let max_ov = self.device.limits().max_texture_dimension_2d.clamp(1, 1024);
        let scale = (max_ov as f32 / doc_w.max(doc_h) as f32).min(1.0);
        let ow = ((doc_w as f32 * scale).round() as u32).clamp(1, max_ov);
        let oh = ((doc_h as f32 * scale).round() as u32).clamp(1, max_ov);

        if self.overview_tex_size != (ow, oh) {
            self.overview_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("stonebridgecraft_doc_overview"),
                size: wgpu::Extent3d {
                    width: ow,
                    height: oh,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.overview_tex_size = (ow, oh);
            self.rebuild_blit_bind_group();
        }

        render_overview_rgba8_banded(doc, ow, oh, &mut self.overview_upload_buf);

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.overview_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.overview_upload_buf,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ow * 4),
                rows_per_image: Some(oh),
            },
            wgpu::Extent3d {
                width: ow,
                height: oh,
                depth_or_array_layers: 1,
            },
        );
        self.has_overview = true;
        self.last_overview_gen = generation;
        self.last_overview_doc_size = (doc_w, doc_h);
    }
}

pub(crate) fn can_use_fast_raster_overview(doc: &Document) -> bool {
    if doc.mode != photocraft_color::ColorMode::Rgb {
        return false;
    }
    doc.layers.iter().filter(|l| l.visible).all(|layer| {
        let is_fast_rgba_surface = match &layer.content {
            photocraft_doc::LayerContent::Raster(s) => s.format().channels() == 4,
            photocraft_doc::LayerContent::Smart(sm) => {
                sm.cache.as_ref().is_some_and(|c| c.format().channels() == 4)
                    && !(sm.filters_enabled && !sm.smart_filters.is_empty())
                    && sm.filter_mask.is_none()
            }
            _ => false,
        };
        is_fast_rgba_surface
            && layer.blend == photocraft_doc::BlendMode::Normal
            && !(layer.effects.enabled && !layer.effects.items.is_empty())
            && !layer.clipped
            && layer.mask.as_ref().is_none_or(|m| !m.enabled)
            && layer.vector_mask.as_ref().is_none_or(|m| !m.enabled)
            && layer.frame.is_none()
            && layer.excluded_channels == 0
            && layer.blend_if.is_default()
            && layer.advanced.is_default()
            && layer.fill_opacity >= 0.999
    })
}

pub(crate) fn render_overview_rgba8_banded(
    doc: &Document,
    ow: u32,
    oh: u32,
    out: &mut Vec<u8>,
) {
    use rayon::prelude::*;

    let doc_w = doc.size.width.max(1);
    let doc_h = doc.size.height.max(1);
    let dw = ow.max(1) as usize;
    let dh = oh.max(1) as usize;
    let needed = dw.saturating_mul(dh).saturating_mul(4);
    out.resize(needed, 0);
    out.fill(0);

    let sw = doc_w as usize;
    let sh = doc_h as usize;
    let max_sx = sw.saturating_sub(1);
    let max_sy = sh.saturating_sub(1);

    if can_use_fast_raster_overview(doc) {
        let raster_layers: Vec<(&photocraft_raster::Surface, Rect, f32)> = doc
            .layers
            .iter()
            .filter(|l| l.visible)
            .filter_map(|layer| {
                let opacity = if layer.opacity.is_finite() {
                    layer.opacity.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if opacity <= 0.001 {
                    return None;
                }
                let surf = match &layer.content {
                    photocraft_doc::LayerContent::Raster(s) => s,
                    photocraft_doc::LayerContent::Smart(sm) => sm.cache.as_ref()?,
                    _ => return None,
                };
                let cb = surf.content_bounds();
                if !cb.is_empty() {
                    Some((surf, cb, opacity))
                } else {
                    None
                }
            })
            .collect();

        if raster_layers.is_empty() {
            return;
        }

        let scale_x = sw as f32 / dw as f32;
        let scale_y = sh as f32 / dh as f32;
        let max_sx_f = max_sx as f32;
        let max_sy_f = max_sy as f32;

        #[inline]
        fn sample_rgba_at(surf: &photocraft_raster::Surface, cb: Rect, x: i32, y: i32) -> [f32; 4] {
            if x < cb.x0 || x >= cb.x1 || y < cb.y0 || y >= cb.y1 {
                return [0.0; 4];
            }
            surf.rgba(x, y)
        }

        out.par_chunks_mut(dw * 4)
            .enumerate()
            .for_each(|(y, row_out)| {
                let sy = ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, max_sy_f);
                let y0 = sy.floor() as i32;
                let y1 = (y0 + 1).min(max_sy as i32);
                let fy = sy - y0 as f32;
                let inv_fy = 1.0 - fy;

                for x in 0..dw {
                    let sx = ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, max_sx_f);
                    let x0 = sx.floor() as i32;
                    let x1 = (x0 + 1).min(max_sx as i32);
                    let fx = sx - x0 as f32;
                    let inv_fx = 1.0 - fx;

                    let w00 = inv_fx * inv_fy;
                    let w10 = fx * inv_fy;
                    let w01 = inv_fx * fy;
                    let w11 = fx * fy;

                    let mut acc_r = 0.0f32;
                    let mut acc_g = 0.0f32;
                    let mut acc_b = 0.0f32;
                    let mut acc_a = 0.0f32;

                    for &(surf, cb, opacity) in &raster_layers {
                        if x1 < cb.x0 || x0 >= cb.x1 || y1 < cb.y0 || y0 >= cb.y1 {
                            continue;
                        }
                        let p00 = sample_rgba_at(surf, cb, x0, y0);
                        let p10 = sample_rgba_at(surf, cb, x1, y0);
                        let p01 = sample_rgba_at(surf, cb, x0, y1);
                        let p11 = sample_rgba_at(surf, cb, x1, y1);

                        let sr = p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11;
                        let sg = p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11;
                        let sb = p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11;
                        let sa_raw = p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11;
                        let sa = if sa_raw.is_finite() {
                            (sa_raw * opacity).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        if sa <= 1e-6 {
                            continue;
                        }
                        let inv_sa = 1.0 - sa;
                        acc_r = sr * sa + acc_r * inv_sa;
                        acc_g = sg * sa + acc_g * inv_sa;
                        acc_b = sb * sa + acc_b * inv_sa;
                        acc_a = sa + acc_a * inv_sa;
                    }

                    let di = x * 4;
                    if acc_a > 1e-6 {
                        let inv_a = 1.0 / acc_a;
                        let vals = [acc_r * inv_a, acc_g * inv_a, acc_b * inv_a, acc_a];
                        for c in 0..4 {
                            let safe = if vals[c].is_finite() {
                                vals[c].clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            row_out[di + c] = (safe * 255.0).round() as u8;
                        }
                    }
                }
            });
        return;
    }

    let buf = photocraft_compose::render_reduced(doc, dw as u32, dh as u32);
    let bw = buf.rect.width().max(1) as usize;
    let bh = buf.rect.height().max(1) as usize;
    let px_slice = buf.px.as_slice();
    out.par_chunks_mut(dw * 4)
        .enumerate()
        .for_each(|(y, row_out)| {
            let sy = y.min(bh.saturating_sub(1));
            let src_row = sy * bw;
            for x in 0..dw {
                let sx = x.min(bw.saturating_sub(1));
                if let Some(p) = px_slice.get(src_row + sx) {
                    let di = x * 4;
                    for c in 0..4 {
                        let safe = if p[c].is_finite() { p[c].clamp(0.0, 1.0) } else { 0.0 };
                        row_out[di + c] = (safe * 255.0).round() as u8;
                    }
                }
            }
        });
}

pub(crate) fn choose_mobile_acc_format(adapter: &wgpu::Adapter) -> wgpu::TextureFormat {
    let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
    let needed = wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_SRC
        | wgpu::TextureUsages::COPY_DST;
    if features.allowed_usages.contains(needed) {
        wgpu::TextureFormat::Rgba16Float
    } else {
        Compositor::preferred_acc_format(adapter)
    }
}

pub(crate) fn compute_vram_safe_doc_tex_size(
    doc_w: u32,
    doc_h: u32,
    hw_max_dim: u32,
    acc_format: wgpu::TextureFormat,
    max_bytes: u64,
) -> (u32, u32) {
    let bpp = match acc_format {
        wgpu::TextureFormat::Rgba32Float => 16u64,
        wgpu::TextureFormat::Rgba16Float => 8u64,
        _ => 4u64,
    };
    let max_dim = hw_max_dim.max(1);
    let mut tw = doc_w.max(1).min(max_dim);
    let mut th = doc_h.max(1).min(max_dim);
    let budget = max_bytes.max(bpp);
    if (tw as u64).saturating_mul(th as u64).saturating_mul(bpp) > budget {
        let scale = ((budget as f64) / ((tw as f64) * (th as f64) * (bpp as f64))).sqrt();
        tw = ((tw as f64 * scale).floor() as u32).clamp(1, max_dim);
        th = ((th as f64 * scale).floor() as u32).clamp(1, max_dim);
    }
    (tw, th)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DocSamplingConfig {
    pub can_filter_doc: bool,
    pub required_features: wgpu::Features,
    pub sampler_binding_type: wgpu::SamplerBindingType,
    pub min_filter: wgpu::FilterMode,
}

pub(crate) fn resolve_doc_sampling_config(
    acc_format: wgpu::TextureFormat,
    adapter_features: wgpu::Features,
) -> DocSamplingConfig {
    let supports_f32_filter = adapter_features.contains(wgpu::Features::FLOAT32_FILTERABLE);
    let can_filter_doc = acc_format != wgpu::TextureFormat::Rgba32Float || supports_f32_filter;
    let required_features =
        if acc_format == wgpu::TextureFormat::Rgba32Float && supports_f32_filter {
            wgpu::Features::FLOAT32_FILTERABLE
        } else {
            wgpu::Features::empty()
        };
    let sampler_binding_type = if can_filter_doc {
        wgpu::SamplerBindingType::Filtering
    } else {
        wgpu::SamplerBindingType::NonFiltering
    };
    let min_filter = if can_filter_doc {
        wgpu::FilterMode::Linear
    } else {
        wgpu::FilterMode::Nearest
    };
    DocSamplingConfig {
        can_filter_doc,
        required_features,
        sampler_binding_type,
        min_filter,
    }
}

/// Crate-level GPU Camera Raw bridge. Caller MUST NOT hold `EngineCore` lock (AB-BA deadlock guard).
pub(crate) fn try_gpu_camera_raw_develop(
    source: &[[f32; 4]],
    key: Option<u64>,
    size: [u32; 2],
    stages: &photocraft_algo::camera_raw::PerPixel,
) -> Option<Vec<[f32; 4]>> {
    let mut r_guard = crate::runtime().renderer.lock();
    r_guard
        .as_mut()?
        .try_develop_camera_raw(source, key, size, stages)
}

#[cfg(test)]
mod v2999_renderer_tests {
    use super::{
        compute_vram_safe_doc_tex_size, render_overview_rgba8_banded, resolve_doc_sampling_config,
    };

    #[test]
    fn test_v300_doc_sampling_config_matches_filterable_rules() {
        // Rgba32Float WITHOUT FLOAT32_FILTERABLE -> NonFiltering + Nearest, empty required_features
        let cfg_no_f32 = resolve_doc_sampling_config(
            wgpu::TextureFormat::Rgba32Float,
            wgpu::Features::empty(),
        );
        assert!(!cfg_no_f32.can_filter_doc);
        assert_eq!(cfg_no_f32.required_features, wgpu::Features::empty());
        assert_eq!(cfg_no_f32.sampler_binding_type, wgpu::SamplerBindingType::NonFiltering);
        assert_eq!(cfg_no_f32.min_filter, wgpu::FilterMode::Nearest);

        // Rgba32Float WITH FLOAT32_FILTERABLE -> Filtering + Linear, requests FLOAT32_FILTERABLE
        let cfg_f32 = resolve_doc_sampling_config(
            wgpu::TextureFormat::Rgba32Float,
            wgpu::Features::FLOAT32_FILTERABLE,
        );
        assert!(cfg_f32.can_filter_doc);
        assert_eq!(cfg_f32.required_features, wgpu::Features::FLOAT32_FILTERABLE);
        assert_eq!(cfg_f32.sampler_binding_type, wgpu::SamplerBindingType::Filtering);
        assert_eq!(cfg_f32.min_filter, wgpu::FilterMode::Linear);

        // Rgba16Float without FLOAT32_FILTERABLE -> Filtering + Linear, empty required_features
        let cfg_f16 = resolve_doc_sampling_config(
            wgpu::TextureFormat::Rgba16Float,
            wgpu::Features::empty(),
        );
        assert!(cfg_f16.can_filter_doc);
        assert_eq!(cfg_f16.required_features, wgpu::Features::empty());
        assert_eq!(cfg_f16.sampler_binding_type, wgpu::SamplerBindingType::Filtering);
        assert_eq!(cfg_f16.min_filter, wgpu::FilterMode::Linear);
    }

    #[test]
    fn test_v301_vram_safe_doc_tex_size_respects_budget_and_hw_limit() {
        // 1) 8000x6000, hw_max_dim=16384, Rgba32Float (16 bpp), 128 MB budget
        let budget = 128u64 * 1024 * 1024;
        let (tw1, th1) = compute_vram_safe_doc_tex_size(
            8000,
            6000,
            16384,
            wgpu::TextureFormat::Rgba32Float,
            budget,
        );
        assert!(tw1 <= 16384 && th1 <= 16384);
        assert!(
            (tw1 as u64) * (th1 as u64) * 16 <= budget,
            "8000x6000 Rgba32Float must fit within 128 MB budget, got {tw1}x{th1}"
        );

        // 2) 1024x1024, hw_max_dim=4096, Rgba16Float (8 bpp), 128 MB -> exact 1024x1024
        let (tw2, th2) = compute_vram_safe_doc_tex_size(
            1024,
            1024,
            4096,
            wgpu::TextureFormat::Rgba16Float,
            budget,
        );
        assert_eq!((tw2, th2), (1024, 1024));

        // 3) Low-end device hw_max_dim=1024 with 2048x2048 doc -> must stay <= 1024
        let (tw3, th3) = compute_vram_safe_doc_tex_size(
            2048,
            2048,
            1024,
            wgpu::TextureFormat::Rgba16Float,
            budget,
        );
        assert!(tw3 <= 1024 && th3 <= 1024, "must respect hw_max_dim=1024, got {tw3}x{th3}");
    }

    #[test]
    fn test_rgba16float_fits_12mp_and_16mp_without_windowing() {
        let budget = 128u64 << 20;
        assert_eq!(
            compute_vram_safe_doc_tex_size(4000, 3000, 8192, wgpu::TextureFormat::Rgba16Float, budget),
            (4000, 3000)
        );
        assert_eq!(
            compute_vram_safe_doc_tex_size(4032, 3024, 8192, wgpu::TextureFormat::Rgba16Float, budget),
            (4032, 3024)
        );
        assert_eq!(
            compute_vram_safe_doc_tex_size(4096, 4096, 8192, wgpu::TextureFormat::Rgba16Float, budget),
            (4096, 4096)
        );
    }

    #[test]
    fn test_giant_doc_triggers_windowing_and_needs_overview() {
        let budget = 128u64 << 20;
        let (tw, th) = compute_vram_safe_doc_tex_size(
            6000,
            4000,
            8192,
            wgpu::TextureFormat::Rgba16Float,
            budget,
        );
        assert!(
            tw < 6000 || th < 4000,
            "24MP doc must trigger viewport windowing, got {tw}x{th}"
        );
        assert!(
            (tw as u64) * (th as u64) * 8 <= budget,
            "windowed Rgba16Float doc texture must stay within 128 MiB budget, got {tw}x{th}"
        );
    }

    #[test]
    fn test_render_overview_rgba8_banded_pixel_accuracy_and_bounds() {
        use photocraft_color::{ColorMode, PixelFormat, SampleType};
        use photocraft_doc::{Document, Layer, LayerContent};
        use photocraft_geom::{Rect, Size};
        use photocraft_raster::Surface;

        let w: u32 = 256;
        let h: u32 = 192;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                if x < 128 {
                    pixels[idx] = 255;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 0;
                    pixels[idx + 3] = 255;
                } else {
                    pixels[idx] = 0;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 255;
                    pixels[idx + 3] = 255;
                }
            }
        }
        let surf = Surface::from_interleaved(
            PixelFormat::RGBA8,
            Rect::new(0, 0, w as i32, h as i32),
            &pixels,
        );
        let mut doc = Document::new("overview_test", Size::new(w, h), ColorMode::Rgb, SampleType::U8);
        doc.layers.push(Layer::new("bg", LayerContent::Raster(surf)));

        let mut buf = Vec::new();
        render_overview_rgba8_banded(&doc, 64, 48, &mut buf);
        assert_eq!(buf.len(), 64 * 48 * 4);

        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * 64 + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };

        // Left-half center (16, 24) -> opaque red
        let left_mid = px(16, 24);
        assert!(
            left_mid[0] > 240 && left_mid[1] < 15 && left_mid[2] < 15 && left_mid[3] > 240,
            "expected red at (16, 24), got {left_mid:?}"
        );

        // Right-half center (48, 24) -> opaque blue
        let right_mid = px(48, 24);
        assert!(
            right_mid[0] < 15 && right_mid[1] < 15 && right_mid[2] > 240 && right_mid[3] > 240,
            "expected blue at (48, 24), got {right_mid:?}"
        );

        // Bottom band (16, 44) & (48, 44) -> proves all 64-row bands were populated
        let left_bot = px(16, 44);
        assert!(
            left_bot[0] > 240 && left_bot[1] < 15 && left_bot[2] < 15 && left_bot[3] > 240,
            "expected red in bottom band (16, 44), got {left_bot:?}"
        );
        let right_bot = px(48, 44);
        assert!(
            right_bot[0] < 15 && right_bot[1] < 15 && right_bot[2] > 240 && right_bot[3] > 240,
            "expected blue in bottom band (48, 44), got {right_bot:?}"
        );
    }

    #[test]
    fn test_v408_fast_raster_overview_blends_semitransparent_layers() {
        use photocraft_color::{ColorMode, PixelFormat, SampleType};
        use photocraft_doc::{Document, Layer, LayerContent, Size};
        use photocraft_geom::Rect;
        use photocraft_raster::Surface;

        let mut doc = Document::new("fast_overview", Size::new(1600, 1200), ColorMode::Rgb, SampleType::U8);

        // Base layer: left half red, right half blue
        let mut base_surf = Surface::new(PixelFormat::RGBA8);
        let left = vec![1.0f32, 0.0, 0.0, 1.0].repeat(800 * 1200);
        base_surf.write_region(Rect::new(0, 0, 800, 1200), &left);
        let right = vec![0.0f32, 0.0, 1.0, 1.0].repeat(800 * 1200);
        base_surf.write_region(Rect::new(800, 0, 1600, 1200), &right);
        doc.layers.push(Layer::new("Base", LayerContent::Raster(base_surf)));

        // Top layer: 50% opaque green over entire canvas
        let mut top_surf = Surface::new(PixelFormat::RGBA8);
        let green = vec![0.0f32, 1.0, 0.0, 1.0].repeat(1600 * 1200);
        top_surf.write_region(Rect::new(0, 0, 1600, 1200), &green);
        let mut top_layer = Layer::new("Green50", LayerContent::Raster(top_surf));
        top_layer.opacity = 0.5;
        doc.layers.push(top_layer);

        assert!(super::can_use_fast_raster_overview(&doc), "2 normal RGBA raster layers must use fast overview path");

        let (ow, oh) = (160u32, 120u32);
        let mut buf = Vec::new();
        render_overview_rgba8_banded(&doc, ow, oh, &mut buf);
        assert_eq!(buf.len(), (ow * oh * 4) as usize);

        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * ow as usize + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };
        // Left (40, 60): 50% green over 100% red -> (~128, ~128, 0, 255)
        let l = px(40, 60);
        assert!(l[0] >= 115 && l[0] <= 140 && l[1] >= 115 && l[1] <= 140 && l[2] < 10 && l[3] > 250, "left blend mismatch: {l:?}");
        // Right (120, 60): 50% green over 100% blue -> (0, ~128, ~128, 255)
        let r = px(120, 60);
        assert!(r[0] < 10 && r[1] >= 115 && r[1] <= 140 && r[2] >= 115 && r[2] <= 140 && r[3] > 250, "right blend mismatch: {r:?}");
    }

    #[test]
    fn test_v408_fast_raster_overview_fallback_on_non_normal_blend_and_effects() {
        use photocraft_color::{ColorMode, PixelFormat, SampleType};
        use photocraft_doc::{BlendMode, Document, Layer, LayerContent, Size};
        use photocraft_geom::Rect;
        use photocraft_raster::Surface;

        let mut doc = Document::new("fallback_overview", Size::new(256, 256), ColorMode::Rgb, SampleType::U8);
        let mut surf = Surface::new(PixelFormat::RGBA8);
        let red = vec![1.0f32, 0.2, 0.2, 1.0].repeat(256 * 256);
        surf.write_region(Rect::new(0, 0, 256, 256), &red);
        let mut layer = Layer::new("MultiplyLayer", LayerContent::Raster(surf));
        layer.blend = BlendMode::Multiply;
        doc.layers.push(layer);

        assert!(!super::can_use_fast_raster_overview(&doc), "Multiply blend must fall back to render_bands");

        let mut buf = Vec::new();
        render_overview_rgba8_banded(&doc, 64, 64, &mut buf);
        assert_eq!(buf.len(), 64 * 64 * 4);
        assert!(buf.iter().any(|&v| v > 0), "fallback render_bands must produce non-zero pixels");

        // Also verify clipped / reduced fill_opacity force fallback
        doc.layers[0].blend = BlendMode::Normal;
        doc.layers[0].clipped = true;
        assert!(!super::can_use_fast_raster_overview(&doc), "clipped layer must fall back to render_bands");
        doc.layers[0].clipped = false;
        doc.layers[0].fill_opacity = 0.5;
        assert!(!super::can_use_fast_raster_overview(&doc), "fill_opacity < 0.999 must fall back to render_bands");
    }

    #[test]
    fn test_v409_fast_raster_overview_rejects_cmyk_and_all_wysiwyg_guards_with_pixel_parity() {
        use photocraft_color::{ColorMode, PixelFormat, SampleType};
        use photocraft_doc::{
            BlendIf, BlendRange, Document, Frame, Knockout, Layer, LayerContent, Path as DocPath,
            Size, VectorMask,
        };
        use photocraft_geom::{Affine, Rect};
        use photocraft_raster::Surface;

        let make_rgb_doc = || {
            let mut doc = Document::new("v409_guard", Size::new(64, 64), ColorMode::Rgb, SampleType::U8);
            let mut base = Surface::new(PixelFormat::RGBA8);
            let blue = vec![0.0f32, 0.0, 1.0, 1.0].repeat(64 * 64);
            base.write_region(Rect::new(0, 0, 64, 64), &blue);
            doc.layers.push(Layer::new("Base", LayerContent::Raster(base)));

            let mut top = Surface::new(PixelFormat::RGBA8);
            let red = vec![1.0f32, 0.0, 0.0, 1.0].repeat(64 * 64);
            top.write_region(Rect::new(0, 0, 64, 64), &red);
            doc.layers.push(Layer::new("Top", LayerContent::Raster(top)));
            doc
        };

        // Sanity: plain RGB 2-layer doc passes fast path
        let clean = make_rgb_doc();
        assert!(super::can_use_fast_raster_overview(&clean), "plain RGB raster doc must pass");

        // 1. ColorMode::Cmyk -> false
        let mut cmyk = make_rgb_doc();
        cmyk.mode = ColorMode::Cmyk;
        assert!(!super::can_use_fast_raster_overview(&cmyk), "CMYK document must fall back");

        // 2. Enabled vector_mask -> false
        let mut vmask = make_rgb_doc();
        vmask.layers[1].vector_mask = Some(VectorMask::new(DocPath::default()));
        assert!(!super::can_use_fast_raster_overview(&vmask), "enabled vector_mask must fall back");

        // 3. layer.frame = Some(...) -> false
        let mut framed = make_rgb_doc();
        framed.layers[1].frame = Some(Box::new(Frame {
            path: DocPath::default(),
            transform: Affine::IDENTITY,
            stroke: None,
        }));
        assert!(!super::can_use_fast_raster_overview(&framed), "layer.frame must fall back");

        // 4. layer.excluded_channels = 1 -> false (+ pixel parity with full flatten)
        let mut excl = make_rgb_doc();
        excl.layers[1].excluded_channels = 1; // exclude Red channel of top layer
        assert!(!super::can_use_fast_raster_overview(&excl), "excluded_channels != 0 must fall back");

        let mut ov_buf = Vec::new();
        render_overview_rgba8_banded(&excl, 64, 64, &mut ov_buf);
        let flat = photocraft_compose::flatten(&excl);
        let flat_mid = flat.get(32, 32);
        let idx = (32 * 64 + 32) * 4;
        for c in 0..4 {
            let expected = (flat_mid[c].clamp(0.0, 1.0) * 255.0).round() as i32;
            let actual = ov_buf[idx + c] as i32;
            assert!(
                (actual - expected).abs() <= 2,
                "fallback pixel mismatch on channel {c}: actual={actual}, expected={expected}"
            );
        }

        // 5. Non-default BlendIf -> false
        let mut bif = make_rgb_doc();
        bif.layers[1].blend_if = BlendIf {
            ranges: vec![[
                BlendRange { black: [64, 64], white: [255, 255] },
                BlendRange::FULL,
            ]],
        };
        assert!(!bif.layers[1].blend_if.is_default());
        assert!(!super::can_use_fast_raster_overview(&bif), "non-default BlendIf must fall back");

        // 6. Non-default AdvancedBlending (Knockout::Shallow) -> false
        let mut adv = make_rgb_doc();
        adv.layers[1].advanced.knockout = Knockout::Shallow;
        assert!(!adv.layers[1].advanced.is_default());
        assert!(!super::can_use_fast_raster_overview(&adv), "non-default AdvancedBlending must fall back");
    }

    #[test]
    fn test_v412_fast_overview_supports_cached_smart_object_and_rejects_filtered_smart() {
        use std::sync::Arc;
        use photocraft_color::{ColorMode, PixelFormat, SampleType};
        use photocraft_doc::{
            BlendMode, Document, Layer, LayerContent, LayerMask, SmartFilter, SmartObject,
            SmartSource,
        };
        use photocraft_geom::{Affine, Rect, Size};
        use photocraft_raster::Surface;

        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let mut doc = Document::new("SmartFast", Size::new(64, 64), ColorMode::Rgb, SampleType::U8);

        let mut base = Surface::new(fmt);
        let white = vec![1.0f32; 64 * 64 * 4];
        base.write_region(Rect::new(0, 0, 64, 64), &white);
        doc.layers.push(Layer::new("Base", LayerContent::Raster(base)));

        let mut smart_surf = Surface::new(fmt);
        let mut blue = vec![0.0f32; 32 * 32 * 4];
        for px in blue.chunks_exact_mut(4) {
            px.copy_from_slice(&[20.0 / 255.0, 80.0 / 255.0, 220.0 / 255.0, 1.0]);
        }
        smart_surf.write_region(Rect::new(16, 16, 48, 48), &blue);
        let sm = SmartObject::new(
            SmartSource::Embedded {
                file_name: "patch.png".into(),
                bytes: Arc::new(Vec::new()),
            },
            Affine::IDENTITY,
            Some(smart_surf),
        );
        doc.layers.push(Layer::new("SmartPatch", LayerContent::Smart(sm)));

        // 1. Cached SmartObject without smart filters or filter mask passes fast path with pixel parity
        assert!(
            super::can_use_fast_raster_overview(&doc),
            "cached RGBA SmartObject without filters must use fast overview path"
        );
        let mut ov_buf = Vec::new();
        render_overview_rgba8_banded(&doc, 32, 32, &mut ov_buf);
        let flat = photocraft_compose::flatten(&doc);
        let flat_mid = flat.get(32, 32);
        let idx = (16 * 32 + 16) * 4;
        for c in 0..4 {
            let expected = (flat_mid[c].clamp(0.0, 1.0) * 255.0).round() as i32;
            let actual = ov_buf[idx + c] as i32;
            assert!(
                (actual - expected).abs() <= 2,
                "smart fast overview pixel mismatch on channel {c}: actual={actual}, expected={expected}"
            );
        }

        // 2. Enabled smart filter -> must fall back
        let mut filtered = doc.clone();
        if let LayerContent::Smart(ref mut sm) = filtered.layers[1].content {
            sm.filters_enabled = true;
            sm.smart_filters.push(SmartFilter {
                command: "filter.blur.gaussianBlur".into(),
                params: serde_json::json!({ "radius": 4.0 }),
                blend: BlendMode::Normal,
                opacity: 1.0,
                visible: true,
            });
        }
        assert!(
            !super::can_use_fast_raster_overview(&filtered),
            "SmartObject with enabled smart_filters must fall back"
        );

        // 3. Smart filter_mask -> must fall back
        let mut masked = doc.clone();
        if let LayerContent::Smart(ref mut sm) = masked.layers[1].content {
            sm.filter_mask = Some(LayerMask::reveal_all());
        }
        assert!(
            !super::can_use_fast_raster_overview(&masked),
            "SmartObject with filter_mask must fall back"
        );

        // 4. Uncached SmartObject -> must fall back
        let mut uncached = doc.clone();
        if let LayerContent::Smart(ref mut sm) = uncached.layers[1].content {
            sm.cache = None;
        }
        assert!(
            !super::can_use_fast_raster_overview(&uncached),
            "SmartObject without cache must fall back"
        );
    }

    #[test]
    fn test_v430_renderer_overview_render_reduced_parity() {
        use photocraft_color::{ColorMode, PixelFormat, SampleType};
        use photocraft_doc::{BlendMode, Document, Layer, LayerContent};
        use photocraft_geom::{Rect, Size};
        use photocraft_raster::Surface;
        let mut doc = Document::new("v430_mult", Size::new(64, 64), ColorMode::Rgb, SampleType::U8);
        let rect = Rect::new(0, 0, 64, 64);
        let bg_px = vec![200u8; 64 * 64 * 4];
        let bg_surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &bg_px);
        doc.layers.push(Layer::new("Bg", LayerContent::Raster(bg_surf)));

        let mut top_px = vec![0u8; 64 * 64 * 4];
        for c in top_px.chunks_exact_mut(4) {
            c[0] = 180; c[1] = 120; c[2] = 60; c[3] = 255;
        }
        let top_surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &top_px);
        let mut top = Layer::new("TopMultiply", LayerContent::Raster(top_surf));
        top.blend = BlendMode::Multiply;
        doc.layers.push(top);

        assert!(!super::can_use_fast_raster_overview(&doc), "Multiply layer must use render_reduced fallback");
        let mut out = vec![0u8; 32 * 32 * 4];
        super::render_overview_rgba8_banded(&doc, 32, 32, &mut out);
        assert!(out.iter().any(|&b| b > 0), "render_reduced fallback must produce non-zero RGBA8 output");
        // Check center pixel is darkened by Multiply (~200/255 * 180/255 * 255 ~= 141)
        let mid = (16 * 32 + 16) * 4;
        assert!(out[mid] > 100 && out[mid] < 175, "red channel multiply mismatch: {}", out[mid]);
        assert_eq!(out[mid + 3], 255, "alpha must be opaque");
    }
}
