// Port of KiCad 10.0.8 3d-viewer/3d_canvas/eda_3d_canvas.cpp (DoRePaint): the GPU side of the 3D view, which draws
// the board before the interface pass and puts the picture into the slot of the 3D view.

use kelvin_app::canvas::slot_rect;
use kelvin_render::CompositeTarget;
use kelvin_render::model3d::canvas::Canvas3d;
use rune::compose::{DeviceKey, Frame};
use rune::render::EffectSite;

use super::MARK;
use crate::shell::State;

struct Gpu {
    key: DeviceKey,
    canvas: Canvas3d,
    generation: u64,
}

#[derive(Default)]
pub struct Viewer3dGpu {
    gpu: Option<Gpu>,
}

impl Viewer3dGpu {
    pub fn render(&mut self, f: &mut Frame<'_, State>) {
        let Some(rect) = slot_rect(&f.rt.instances, MARK) else { return };
        let key = f.device_key();
        let (device, queue) = (f.device, f.queue);
        let waker = f.rt.state.waker.clone();
        let viewer = &mut f.rt.state.viewer3d;
        let Some(built) = &viewer.built else { return };
        if self.gpu.as_ref().is_none_or(|gpu| gpu.key != key) {
            self.gpu = Some(Gpu { key, canvas: Canvas3d::new(device, queue), generation: 0 });
        }
        let gpu = self.gpu.as_mut().expect("made above");
        if gpu.generation != viewer.generation {
            gpu.canvas.upload(device, queue, &built.lists);
            gpu.generation = viewer.generation;
        }
        let size = (rect[2].round().max(1.0) as u32, rect[3].round().max(1.0) as u32);
        viewer.scale = f.rt.env.scale;
        viewer.camera.set_cur_window_size([size.0 as i32, size.1 as i32]);
        viewer.gizmo.set_viewport(0, 0, size.0 as i32, size.1 as i32);
        if viewer.cfg.render_engine != 0 {
            viewer.tracing.advance(&built.raytrace, &viewer.camera, [size.0, size.1], viewer.generation, waker);
            if let Some(picture) = &viewer.tracing.picture {
                gpu.canvas.show_picture(device, queue, &picture.rgba, (picture.size[0], picture.size[1]));
                return;
            }
        }
        let highlighted = viewer.highlighted_footprints(built, &f.rt.state.selected);
        gpu.canvas.render(device, queue, f.encoder, &built.adapter, &built.lists, &viewer.camera, &viewer.gizmo, &highlighted, size);
    }

    pub fn composite(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, site: &EffectSite<'_>) -> bool {
        if site.mark != MARK {
            return false;
        }
        let Some(gpu) = self.gpu.as_mut() else { return true };
        let r = site.instance.rect;
        let rect = [r[0].round() - site.origin[0], r[1].round() - site.origin[1], r[2].round().max(1.0), r[3].round().max(1.0)];
        gpu.canvas.composite(device, queue, pass, CompositeTarget { format: site.format, linear: !site.srgb_blend, size: site.size }, rect);
        true
    }
}
