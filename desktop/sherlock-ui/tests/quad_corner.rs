//! The corners of iced's quads (lot UI-14b): the patched `rounded_box_sdf` of
//! `third_party/iced_wgpu`, run by wgpu on the Vulkan driver of the machine (lavapipe in the
//! CI), compared pixel by pixel with the curve of `sherlock_ui::corner`, as iced's solid quad
//! pipeline calls it.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use sherlock_ui::corner::{CORNER_SMOOTHING, signed_distance};

    const SIDE: u32 = 96;
    const RADIUS: f32 = 24.0;

    /// Entry points around the patched function, as `quad/solid.wgsl` calls it: twice the
    /// coordinates, the full size, twice the radius, the distance halved.
    const ENTRY: &str = r#"
    struct Out {
        @builtin(position) position: vec4<f32>,
    }

    @vertex
    fn vs_main(@builtin(vertex_index) index: u32) -> Out {
        var corners = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
        var out: Out;
        out.position = vec4<f32>(corners[index], 0.0, 1.0);
        return out;
    }

    @fragment
    fn fs_main(input: Out) -> @location(0) vec4<f32> {
        let size = vec2<f32>(SIDE, SIDE);
        let dist = rounded_box_sdf(-(input.position.xy - size * 0.5) * 2.0, size, vec4(RADIUS * 2.0)) / 2.0;
        let alpha = clamp(0.5 - dist, 0.0, 1.0);
        return vec4<f32>(alpha, alpha, alpha, 1.0);
    }
    "#;

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = pin!(future);
        let mut context = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
            std::thread::yield_now();
        }
    }

    /// The coverage of each pixel of the quad, row by row, or `None` without a Vulkan adapter.
    fn draw() -> Option<Vec<f32>> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..Default::default()
        });
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .ok()?;
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("quad corner"),
            required_limits: wgpu::Limits::downlevel_defaults(),
            ..Default::default()
        }))
        .unwrap();
        let quad = include_str!("../../../third_party/iced_wgpu/src/shader/quad.wgsl");
        let entry = ENTRY
            .replace("SIDE", &format!("{SIDE}.0"))
            .replace("RADIUS", &format!("{RADIUS:?}"));
        let source = format!("{quad}\n{entry}");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("quad corner"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("quad corner"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("quad corner"),
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let row = (SIDE * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quad corner"),
            size: u64::from(row) * u64::from(SIDE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("quad corner"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&pipeline);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(SIDE),
                },
            },
            wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        receiver.recv().unwrap().unwrap();
        let data = readback.slice(..).get_mapped_range();
        let coverage = data
            .chunks(row as usize)
            .flat_map(|line| {
                line[..(SIDE * 4) as usize]
                    .chunks(4)
                    .map(|p| f32::from(p[0]) / 255.0)
            })
            .collect();
        Some(coverage)
    }

    #[test]
    fn the_corners_of_iced_s_quads_follow_the_continuous_curve() {
        let Some(drawn) = draw() else {
            assert!(
                std::env::var_os("CI").is_none(),
                "the CI has lavapipe (mesa-vulkan-drivers): a Vulkan adapter must be found"
            );
            return;
        };
        let half = SIDE as f32 / 2.0;
        let mut worst = 0.0f32;
        for y in 0..SIDE {
            for x in 0..SIDE {
                let p = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
                let d = signed_distance(p, (half, half), RADIUS, CORNER_SMOOTHING);
                let expected = (0.5 - d).clamp(0.0, 1.0);
                worst = worst.max((drawn[(y * SIDE + x) as usize] - expected).abs());
            }
        }
        assert!(worst < 0.08, "off by {worst}");
    }

    #[test]
    fn iced_s_quads_take_the_token() {
        let quad = include_str!("../../../third_party/iced_wgpu/src/shader/quad.wgsl");
        let line = format!("const CORNER_SMOOTHING: f32 = {CORNER_SMOOTHING:?};");
        assert!(quad.contains(&line), "{line} in third_party/iced_wgpu");
        let engine = include_str!("../../../third_party/iced_tiny_skia/src/engine.rs");
        assert!(
            engine.contains(&line),
            "{line} in third_party/iced_tiny_skia"
        );
    }
}
