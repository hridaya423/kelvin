use kelvin_engine::pcb::footprint::Footprint;
use rune::Mods;

use super::super::palette::form;
use super::super::{State, View};
use super::{Active, edit};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn footprints(s: &State) -> Vec<Footprint> {
    s.engine.as_ref().unwrap().design().pcb().footprints.clone()
}

fn gap_form(s: &mut State, size: &str) {
    s.ui.palette_open = true;
    super::super::palette::open_form(s, "board.add_microwave_gap");
    s.palette.form.as_mut().expect("the form of the gap").fill("size", size);
    form::check(s);
    form::apply(s);
}

#[test]
fn a_microwave_footprint_follows_the_cursor_a_click_places_it_and_the_form_asks_again_until_escape() {
    let path = std::path::Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let before = footprints(&s).len();
    gap_form(&mut s, "300000");
    assert_eq!(footprints(&s).len(), before + 1, "the form adds the gap");
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the gap follows the cursor");
    let point = s.ui.pointer.unwrap_or([600.0, 400.0]);
    edit::moved(&mut s, [point[0] + 80.0, point[1] + 40.0], Mods::default());
    edit::commit(&mut s);
    let placed = footprints(&s);
    assert_eq!(placed.len(), before + 1, "the click places the gap once");
    let gap = placed.last().unwrap();
    assert_ne!((gap.pos.x, gap.pos.y), (0, 0), "the gap is where the click put it");
    assert!(s.palette.form.as_ref().is_some_and(|form| form.name == "board.add_microwave_gap"), "the form asks for the next gap");
    assert!(s.tools.active.is_none());

    gap_form(&mut s, "300000");
    assert_eq!(footprints(&s).len(), before + 2);
    super::cancel(&mut s);
    assert_eq!(footprints(&s).len(), before + 1, "Esc puts the carried gap back");
    assert!(s.tools.active.is_none(), "Esc ends the tool");
}

#[test]
fn draw_microwave_lines_takes_two_clicks_and_asks_for_the_inductor_between_them_then_starts_again() {
    let path = std::path::Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let before = footprints(&s).len();
    s.run(crate::shell::keymap::Action::DrawMicrowaveLine);
    assert!(matches!(s.tools.active, Some(Active::MicrowaveLine(_))), "the entry starts the tool");
    let click = |s: &mut State, x: f32, y: f32| super::microwave_line::click(s, [x, y], Mods::default());
    click(&mut s, 700.0, 400.0);
    assert!(s.palette.form.is_none(), "the first click only sets the start");
    super::microwave_line::moved(&mut s, [860.0, 400.0], Mods::default());
    click(&mut s, 860.0, 400.0);
    let form = s.palette.form.as_ref().expect("the second click opens the form of the inductor");
    assert_eq!(form.name, "board.add_microwave_inductor");
    assert!(matches!(s.tools.active, Some(Active::MicrowaveLine(ref line)) if !line.started()), "the tool starts again");
    super::cancel(&mut s);
    assert!(s.tools.active.is_none(), "Esc with no start set ends the tool");
    assert_eq!(footprints(&s).len(), before);
}
