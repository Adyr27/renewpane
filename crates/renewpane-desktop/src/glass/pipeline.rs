use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use iced::mouse;
use iced::widget::shader::{self, wgpu, Viewport};
use iced::Rectangle;

use super::uniforms::{GlassCardUniforms, GlassUniforms};

pub const LIQUID_GLASS_WGSL: &str = include_str!("../../../../assets/shaders/liquid_glass.wgsl");
pub const FROSTED_LITE_WGSL: &str = include_str!("../../../../assets/shaders/frosted_lite.wgsl");
pub const GLASS_CARD_WGSL: &str = include_str!("../../../../assets/shaders/glass_card.wgsl");

const CARD_RING_SLOTS: u32 = 512;

#[derive(Debug, Clone)]
pub struct LiquidGlassProgram {
    pub uniforms: GlassUniforms,
}

impl<Message> shader::Program<Message> for LiquidGlassProgram {
    type State = ();
    type Primitive = LiquidGlassPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        LiquidGlassPrimitive {
            uniforms: self.uniforms,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LiquidGlassPrimitive {
    uniforms: GlassUniforms,
}

struct GlassPipeline {
    tier1_pipeline: wgpu::RenderPipeline,
    tier2_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl GlassPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let tier1_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("renewpane_liquid_glass"),
            source: wgpu::ShaderSource::Wgsl(LIQUID_GLASS_WGSL.into()),
        });
        let tier2_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("renewpane_frosted_lite"),
            source: wgpu::ShaderSource::Wgsl(FROSTED_LITE_WGSL.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass_uniforms_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let make_pipeline = |label: &str, module: &wgpu::ShaderModule| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: "vs_main",
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: "fs_main",
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            })
        };

        let tier1_pipeline = make_pipeline("tier1_liquid_glass", &tier1_module);
        let tier2_pipeline = make_pipeline("tier2_frosted_lite", &tier2_module);

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_uniforms_buffer"),
            size: std::mem::size_of::<GlassUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_uniforms_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        Self {
            tier1_pipeline,
            tier2_pipeline,
            uniform_buffer,
            bind_group,
        }
    }
}

impl shader::Primitive for LiquidGlassPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut shader::Storage,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if !storage.has::<GlassPipeline>() {
            storage.store(GlassPipeline::new(device, format));
        }
        let Some(pipeline) = storage.get::<GlassPipeline>() else {
            return;
        };

        let mut uniforms = self.uniforms;
        let scale = viewport.scale_factor() as f32;
        uniforms.resolution = [
            (bounds.width * scale).max(1.0),
            (bounds.height * scale).max(1.0),
        ];
        uniforms.corner_radius *= scale;
        uniforms.blur_px *= scale;
        uniforms.cursor_pos = [
            self.uniforms.cursor_pos[0] * scale,
            self.uniforms.cursor_pos[1] * scale,
        ];

        queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &shader::Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(pipeline) = storage.get::<GlassPipeline>() else {
            return;
        };
        if clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("renewpane_glass_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_viewport(
            clip_bounds.x as f32,
            clip_bounds.y as f32,
            clip_bounds.width as f32,
            clip_bounds.height as f32,
            0.0,
            1.0,
        );

        let active_pipeline = if self.uniforms.quality_tier == 2 {
            &pipeline.tier2_pipeline
        } else {
            &pipeline.tier1_pipeline
        };

        pass.set_pipeline(active_pipeline);
        pass.set_bind_group(0, &pipeline.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[derive(Debug, Clone)]
pub struct GlassCardProgram {
    pub uniforms: GlassCardUniforms,
}

impl<Message> shader::Program<Message> for GlassCardProgram {
    type State = ();
    type Primitive = GlassCardPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        GlassCardPrimitive {
            uniforms: self.uniforms,
            slot_offset: Arc::new(AtomicU32::new(0)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GlassCardPrimitive {
    uniforms: GlassCardUniforms,
    slot_offset: Arc<AtomicU32>,
}

impl GlassCardPrimitive {
    #[allow(dead_code)]
    pub fn new(uniforms: GlassCardUniforms) -> Self {
        Self {
            uniforms,
            slot_offset: Arc::new(AtomicU32::new(0)),
        }
    }
}

struct GlassCardPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    stride: u32,
    next_slot: u32,
}

impl GlassCardPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("renewpane_glass_card"),
            source: wgpu::ShaderSource::Wgsl(GLASS_CARD_WGSL.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass_card_uniforms_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(
                        std::mem::size_of::<GlassCardUniforms>() as u64
                    ),
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass_card_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glass_card_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: "vs_main",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let align = device.limits().min_uniform_buffer_offset_alignment.max(256);
        let raw_size = std::mem::size_of::<GlassCardUniforms>() as u32;
        let stride = raw_size.div_ceil(align) * align;

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_card_uniforms_ring"),
            size: u64::from(stride) * u64::from(CARD_RING_SLOTS),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_card_uniforms_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: NonZeroU64::new(std::mem::size_of::<GlassCardUniforms>() as u64),
                }),
            }],
        });

        Self {
            pipeline,
            uniform_buffer,
            bind_group,
            stride,
            next_slot: 0,
        }
    }

    fn alloc_offset(&mut self) -> u32 {
        let slot = self.next_slot;
        self.next_slot = (self.next_slot + 1) % CARD_RING_SLOTS;
        slot * self.stride
    }
}

impl shader::Primitive for GlassCardPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut shader::Storage,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if !storage.has::<GlassCardPipeline>() {
            storage.store(GlassCardPipeline::new(device, format));
        }
        let Some(pipeline) = storage.get_mut::<GlassCardPipeline>() else {
            return;
        };

        let offset = pipeline.alloc_offset();
        self.slot_offset.store(offset, Ordering::Relaxed);

        let scale = viewport.scale_factor() as f32;
        let phys = viewport.physical_size();

        let mut uniforms = self.uniforms;
        uniforms.card_origin = [bounds.x * scale, bounds.y * scale];
        uniforms.card_size = [
            (bounds.width * scale).max(1.0),
            (bounds.height * scale).max(1.0),
        ];
        uniforms.window_size = [(phys.width as f32).max(1.0), (phys.height as f32).max(1.0)];
        uniforms.corner_radius *= scale;
        uniforms.blur_px *= scale;
        uniforms.cursor_pos = [
            self.uniforms.cursor_pos[0] * scale,
            self.uniforms.cursor_pos[1] * scale,
        ];

        queue.write_buffer(
            &pipeline.uniform_buffer,
            u64::from(offset),
            bytemuck::bytes_of(&uniforms),
        );
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &shader::Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(pipeline) = storage.get::<GlassCardPipeline>() else {
            return;
        };
        if clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }

        let offset = self.slot_offset.load(Ordering::Relaxed);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("renewpane_glass_card_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_viewport(
            clip_bounds.x as f32,
            clip_bounds.y as f32,
            clip_bounds.width as f32,
            clip_bounds.height as f32,
            0.0,
            1.0,
        );

        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &pipeline.bind_group, &[offset]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgsl_shaders_contain_required_entry_points_and_wcag_clamp() {
        assert!(LIQUID_GLASS_WGSL.contains("fn vs_main"));
        assert!(LIQUID_GLASS_WGSL.contains("fn fs_main"));
        assert!(LIQUID_GLASS_WGSL.contains("fn clamp_glass_contrast"));
        assert!(LIQUID_GLASS_WGSL.contains("fn sd_squircle"));
        assert!(FROSTED_LITE_WGSL.contains("fn vs_main"));
        assert!(FROSTED_LITE_WGSL.contains("fn fs_main"));
        assert!(GLASS_CARD_WGSL.contains("fn vs_main"));
        assert!(GLASS_CARD_WGSL.contains("fn fs_main"));
        assert!(GLASS_CARD_WGSL.contains("fn clamp_glass_contrast"));
        assert!(GLASS_CARD_WGSL.contains("fn sd_squircle"));
        assert!(GLASS_CARD_WGSL.contains("struct GlassCardUniforms"));
    }
}
