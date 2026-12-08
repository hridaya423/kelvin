use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use kelvin_render::pcb::Palette;
use rune::{Color, Pixels};

use super::agents::take_connections;
use crate::project_manager::plate;
use crate::project_manager::welcome::demo_project;
use crate::shell::State;
use crate::theme::srgb;

const SHOWPIECE: &str = "royalblue54L_feather";
const PREVIEW: [f32; 2] = [360.0, 440.0];
const PREVIEW_MARGIN: u32 = 40;
pub const DEMO_ROOM: [f32; 2] = [288.0, 160.0];
const DEMO_MARGIN: f32 = 16.0;

pub struct Picture {
    pub pixels: Pixels,
    pub size: [f32; 2],
    pub ground: Color,
    pub facts: Option<plate::Facts>,
}

#[derive(Default)]
pub struct Pictures {
    pub previews: [Option<Picture>; 3],
    pub demos: Vec<Option<Picture>>,
    asked: bool,
    drawn: Option<Receiver<Drawn>>,
}

enum Drawn {
    Preview(Vec<plate::Canvas>),
    Demo(usize, plate::Picture),
}

fn preview(canvas: plate::Canvas) -> Picture {
    let pixels = Pixels::new();
    let ground = srgb([0, 1, 2].map(|c| f32::from(canvas.rgba[c]) / 255.0));
    let size = canvas.size.map(|side| side as f32 / plate::SCALE);
    pixels.set(canvas.size[0], canvas.size[1], canvas.rgba);
    Picture { pixels, size, ground, facts: None }
}

fn split(light: &plate::Canvas, dark: &plate::Canvas) -> plate::Canvas {
    let [w, h] = light.size.map(|side| side as usize);
    let mut rgba = light.rgba.clone();
    for y in 0..h {
        let from = (w * (2 * h - y) / (2 * h)).saturating_sub(w / 4).min(w);
        let span = y * w * 4 + from * 4..(y + 1) * w * 4;
        rgba[span.clone()].copy_from_slice(&dark.rgba[span]);
    }
    plate::Canvas { size: light.size, rgba }
}

fn jobs(previews: bool, demos: &[PathBuf]) -> Vec<Box<dyn FnOnce() -> Option<Drawn> + Send>> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Option<Drawn> + Send>> = Vec::new();
    if previews
        && let Some(project) = demo_project(&std::env::var("KELVIN_SETUP_BOARD").unwrap_or_else(|_| SHOWPIECE.to_owned())) {
        let board = project.with_extension("kicad_pcb");
        let size = PREVIEW.map(|side| (side * plate::SCALE) as u32);
        jobs.push(Box::new(move || plate::canvases(&board, &[Palette::Porcelain, Palette::Kelvin], size, PREVIEW_MARGIN).map(Drawn::Preview)));
    }
    for (index, project) in demos.iter().enumerate() {
        let board = project.with_extension("kicad_pcb");
        jobs.push(Box::new(move || plate::draw(&board, DEMO_ROOM, DEMO_MARGIN).map(|picture| Drawn::Demo(index, picture))));
    }
    jobs
}

impl Pictures {
    fn take(&mut self, drawn: Drawn) {
        match drawn {
            Drawn::Preview(canvases) => {
                if let Ok([light, dark]) = <[plate::Canvas; 2]>::try_from(canvases) {
                    let system = preview(split(&light, &dark));
                    self.previews = [Some(preview(light)), Some(preview(dark)), Some(system)];
                }
            }
            Drawn::Demo(index, picture) => {
                let pixels = Pixels::new();
                let size = picture.size.map(|side| side as f32 / plate::SCALE);
                pixels.set(picture.size[0], picture.size[1], picture.rgba);
                if let Some(slot) = self.demos.get_mut(index) {
                    *slot = Some(Picture { pixels, size, ground: Color::TRANSPARENT, facts: Some(picture.facts) });
                }
            }
        }
    }

    pub fn draw_now(&mut self, previews: bool, demos: &[PathBuf]) {
        self.asked = true;
        self.demos = demos.iter().map(|_| None).collect();
        for drawn in jobs(previews, demos).into_iter().filter_map(|job| job()) {
            self.take(drawn);
        }
    }
}

pub fn poll(s: &mut State) -> bool {
    let connected = take_connections(s);
    let waker = s.waker.clone();
    let Some(open) = s.start_wizard.as_mut() else { return connected };
    let pictures = &mut open.pictures;
    if !pictures.asked {
        let Some(waker) = waker else { return connected };
        pictures.asked = true;
        let demos: Vec<PathBuf> = open.choices.demos.iter().map(|demo| demo.file.clone()).collect();
        pictures.demos = demos.iter().map(|_| None).collect();
        let (send, drawn) = channel();
        pictures.drawn = Some(drawn);
        for job in jobs(true, &demos) {
            let (send, waker) = (send.clone(), waker.clone());
            let _ = rune::task::spawn("kelvin-setup-picture", move || {
                if let Some(drawn) = job() {
                    let _ = send.send(drawn);
                    waker();
                }
            });
        }
        return connected;
    }
    let drawn: Vec<Drawn> = pictures.drawn.as_ref().map(|drawn| drawn.try_iter().collect()).unwrap_or_default();
    let changed = !drawn.is_empty();
    for drawn in drawn {
        pictures.take(drawn);
    }
    changed || connected
}
