use std::path::Path;

use rune::{AppSpec, Env};

use super::open::Opening;
use super::{State, open, space};
use crate::theme;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const WIDTH: f32 = 1440.0;

#[test]
fn the_panels_stay_inside_the_window_while_a_project_opens() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let spec = AppSpec {
        scenes: super::SCENES,
        fonts: theme::text::FONTS,
        families: theme::text::FAMILIES,
        setup: Some(super::setup),
        poll: Some(super::poll),
        on_key: Some(super::on_key),
        ..AppSpec::new("Kelvin", (WIDTH, 900.0), super::init, super::view)
    };
    let mut rt = rune::App::new(spec).headless_runtime((WIDTH, 900.0), Env::default());
    rt.frame(0.0);
    rt.update(|s: &mut State, _| s.install(open::open(path, s.look(), None).unwrap()));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s: &mut State, _| s.opening = Opening::Empty);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s: &mut State, _| s.opening = Opening::Ready);
    let mut seen = false;
    for frame in 0..90 {
        rt.frame(1.0 / 60.0);
        for e in rt.elements() {
            let [x, _, w, _] = e.rect;
            let key = e.key.as_deref().unwrap_or("");
            if key.starts_with("checks") || key == "right" {
                seen |= key == "checks";
                assert!(x + w <= WIDTH - space::EDGE + 0.5, "frame {frame}: {key} ends at {}", x + w);
            }
        }
    }
    assert!(seen, "the Checks card is on screen");
}
