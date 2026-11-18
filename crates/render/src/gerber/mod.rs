// Port of KiCad 10.0.8 gerbview/gerbview_painter.cpp (GERBVIEW_PAINTER::draw, GERBVIEW_RENDER_SETTINGS::GetColor) and gerbview/gerbview_draw_panel_gal.cpp (SetTopLayer).

mod shapes;

use std::ops::Range;

use kelvin_engine::geom::V2;
use kelvin_engine::gerber::GerberImage;

use crate::scene::{Emphasis, Handle, Knockout, LayerId, LayerStyle, Rgb, Scene};

pub struct Run {
    pub layer: LayerId,
    pub clear: bool,
}

pub struct Drawn {
    pub runs: Vec<Run>,
    pub items: Vec<Range<u32>>,
    pub bounds: Option<(V2, V2)>,
}

impl Drawn {
    fn has_clear(&self) -> bool {
        self.runs.iter().any(|r| r.clear)
    }
}

pub struct Look<'a> {
    pub colors: &'a [Rgb],
    pub opacity: f32,
    pub visible: &'a [bool],
    pub diff: &'a [bool],
    pub order: &'a [usize],
    pub ghost: Option<Rgb>,
}

pub struct Gerbers {
    pub images: Vec<Drawn>,
    owners: Vec<(u32, u32)>,
}

pub fn build(images: &[&GerberImage], background: Rgb) -> (Scene, Gerbers) {
    let mut scene = Scene::new(background);
    let mut owners = Vec::new();
    let mut drawn = Vec::with_capacity(images.len());
    let style = LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true };
    for (number, image) in images.iter().enumerate() {
        let mut runs: Vec<Run> = Vec::new();
        let mut items = Vec::with_capacity(image.items.len());
        let mut bounds: Option<(V2, V2)> = None;
        let mut out = Vec::new();
        for (index, item) in image.items.iter().enumerate() {
            let first = owners.len() as u32;
            out.clear();
            if let Some(geo) = image.prepare(item) {
                shapes::of(&geo, &mut out);
            }
            if !out.is_empty() && runs.last().is_none_or(|r| r.clear != item.clear) {
                runs.push(Run { layer: scene.add_layer(style), clear: item.clear });
            }
            for shape in &out {
                let handle = scene.insert(runs.last().expect("a run holds every drawn item").layer, shape);
                owners.push((number as u32, index as u32));
                if let Some((lo, hi)) = scene.bounds(handle) {
                    bounds = Some(match bounds {
                        Some((a, b)) => (V2::new(a.x.min(lo.x), a.y.min(lo.y)), V2::new(b.x.max(hi.x), b.y.max(hi.y))),
                        None => (lo, hi),
                    });
                }
            }
            items.push(first..owners.len() as u32);
        }
        drawn.push(Drawn { runs, items, bounds });
    }
    (scene, Gerbers { images: drawn, owners })
}

impl Gerbers {
    pub fn show(&self, scene: &mut Scene, look: &Look) {
        let mut order = Vec::new();
        for &number in look.order {
            let Some(drawn) = self.images.get(number) else { continue };
            let knockout = look.ghost.is_none() && drawn.has_clear();
            for run in &drawn.runs {
                let color = match (run.clear, look.ghost) {
                    (true, Some(ghost)) => ghost,
                    _ => look.colors[number],
                };
                scene.set_layer_style(run.layer, LayerStyle { color, opacity: look.opacity, visible: look.visible[number] });
                scene.set_layer_knockout(run.layer, knockout.then_some(Knockout { group: number as u32, clear: run.clear }));
                scene.set_layer_diff(run.layer, look.diff[number]);
                order.push(run.layer);
            }
        }
        scene.set_layer_order(&order);
    }

    pub fn owner(&self, handle: Handle) -> (usize, usize) {
        let (image, item) = self.owners[handle.0 as usize];
        (image as usize, item as usize)
    }

    pub fn handles(&self, image: usize, item: usize) -> impl Iterator<Item = Handle> + '_ {
        self.images[image].items[item].clone().map(Handle)
    }

    pub fn emphasize(&self, scene: &mut Scene, bright: impl Fn(usize, usize) -> bool) {
        for (handle, &(image, item)) in self.owners.iter().enumerate() {
            let emphasis = if bright(image as usize, item as usize) { Emphasis::Highlight } else { Emphasis::Normal };
            scene.set_emphasis(Handle(handle as u32), emphasis);
        }
    }

    pub fn bounds(&self, images: impl IntoIterator<Item = usize>) -> Option<(V2, V2)> {
        images.into_iter().filter_map(|i| self.images.get(i).and_then(|d| d.bounds)).reduce(|(a, b), (lo, hi)| (V2::new(a.x.min(lo.x), a.y.min(lo.y)), V2::new(b.x.max(hi.x), b.y.max(hi.y))))
    }
}
