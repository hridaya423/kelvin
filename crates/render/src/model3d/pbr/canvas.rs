use kelvin_engine::pcb::model3d::viewer::board_adapter::BoardAdapter;

use super::super::camera::TrackBall;
use super::super::create_scene::OpenglScene;
use super::super::gpu::{Renderer3d, DEPTH_STENCIL_FORMAT};
use super::super::render_3d_opengl::{redraw, Command, GlState, SceneLists};
use super::super::spheres_gizmo::SpheresGizmo;
use super::instances::Instances;
use super::renderer::{Studio, View, OUTPUT_FORMAT};
use super::scene::StudioScene;
use super::util::{texture, TextureSpec};

pub struct StudioCanvas {
    studio: Option<Studio>,
    navigator: Renderer3d,
    empty: SceneLists,
    state: GlState,
    depth: Option<((u32, u32), wgpu::TextureView)>,
}

impl StudioCanvas {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> StudioCanvas {
        let empty = SceneLists::new(&OpenglScene { grids: vec![Vec::new(); 4], ..OpenglScene::default() });
        let mut navigator = Renderer3d::new(device, queue, OUTPUT_FORMAT, 1);
        navigator.upload(device, queue, &empty);
        StudioCanvas { studio: None, navigator, empty, state: GlState::default(), depth: None }
    }

    pub fn reset_scene(&mut self) {
        self.studio = None;
    }

    pub fn bake_seconds(&self) -> Option<f64> {
        self.studio.as_ref().map(|studio| studio.bake_seconds)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        adapter: &BoardAdapter,
        scene: &StudioScene,
        view: &View,
        make: &dyn Fn() -> Instances,
        navigator: &SpheresGizmo,
        size: (u32, u32),
        output: &wgpu::TextureView,
    ) {
        let studio = self.studio.get_or_insert_with(|| Studio::new(device, queue, scene));
        studio.render(device, queue, encoder, scene, view, make, size, output);
        self.draw_navigator(device, queue, encoder, adapter, view.camera, navigator, size, output);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_navigator(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, adapter: &BoardAdapter, camera: &TrackBall, navigator: &SpheresGizmo, size: (u32, u32), output: &wgpu::TextureView) {
        let mut frame = redraw(adapter, &self.empty, &mut self.state, camera, Some(navigator), &[], false);
        if frame.navigator.is_none() {
            return;
        }
        frame.commands.retain(|command| matches!(command, Command::Navigator { .. } | Command::NavigatorSphere { .. } | Command::NavigatorRing { .. } | Command::NavigatorLines { .. }));
        self.navigator.prepare(device, queue, &frame);
        if self.depth.as_ref().is_none_or(|(at, _)| *at != size) {
            let spec = TextureSpec { label: "studio navigator depth", size, layers: 1, mips: 1, samples: 1, format: DEPTH_STENCIL_FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT };
            self.depth = Some((size, texture(device, spec).create_view(&Default::default())));
        }
        let depth = &self.depth.as_ref().expect("made above").1;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("studio navigator"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: output, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard }),
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.navigator.draw(&mut pass, &frame);
    }
}
