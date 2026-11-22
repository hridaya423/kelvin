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
fn the_shape_file_of_the_polygon_and_the_image_of_the_reference_image_have_a_browse_panel_that_lists_the_files_that_fit() {
    let path = std::path::Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    s.ui.palette_open = true;
    super::super::palette::open_form(&mut s, "board.add_microwave_polygon");
    let draft = s.palette.form.as_ref().and_then(|form| form.import.as_ref()).expect("the polygon form has a file chooser");
    assert!(draft.lists(std::path::Path::new("shape.txt")) && draft.lists(std::path::Path::new("shape")), "every file can hold a shape description");
    super::super::palette::open_form(&mut s, "board.add_reference_image");
    let draft = s.palette.form.as_ref().and_then(|form| form.import.as_ref()).expect("the image form has a file chooser");
    assert!(draft.lists(std::path::Path::new("logo.PNG")) && draft.lists(std::path::Path::new("photo.jpg")) && !draft.lists(std::path::Path::new("logo.svg")), "the engine takes PNG, JPEG, GIF and BMP files");
    super::super::palette::open_form(&mut s, "board.add_microwave_gap");
    assert!(s.palette.form.as_ref().is_some_and(|form| form.import.is_none()), "a form without a file field has no chooser");
}

#[test]
fn place_reference_images_asks_for_the_file_first_then_the_image_follows_the_cursor_and_a_click_places_it() {
    let path = std::path::Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let images = |s: &State| s.engine.as_ref().unwrap().design().pcb().drawings.iter().filter_map(|drawing| if let kelvin_engine::pcb::item::Drawing::ReferenceImage(image) = drawing { Some(image.pos) } else { None }).collect::<Vec<_>>();
    let dir = std::env::temp_dir().join("kelvin-reference-image-carry");
    std::fs::create_dir_all(&dir).unwrap();
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    png.extend(40u32.to_be_bytes());
    png.extend(20u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let file = dir.join("ref.png");
    std::fs::write(&file, png).unwrap();
    let before = images(&s).len();
    assert!(super::draw::action(&mut s, crate::shell::keymap::Action::DrawReferenceImage));
    assert!(s.palette.form.as_ref().is_some_and(|form| form.name == "board.add_reference_image"), "the action asks for the file first");
    assert!(s.tools.active.is_none() && images(&s).len() == before, "nothing is placed before the file is chosen");
    s.palette.form.as_mut().unwrap().fill("file", &file.to_string_lossy());
    form::check(&mut s);
    form::apply(&mut s);
    assert_eq!(images(&s).len(), before + 1, "the form adds the image");
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the image follows the cursor");
    assert_eq!(super::status(&s).as_deref(), Some("Place a reference image \u{b7} click to place \u{b7} Esc puts it back"));
    let point = s.ui.pointer.unwrap_or([600.0, 400.0]);
    edit::moved(&mut s, [point[0] + 80.0, point[1] + 40.0], Mods::default());
    edit::commit(&mut s);
    let placed = images(&s);
    assert_eq!(placed.len(), before + 1, "the click places the image once");
    assert_ne!((placed.last().unwrap().x, placed.last().unwrap().y), (0, 0), "the image is where the click put it");
    assert!(s.palette.form.as_ref().is_some_and(|form| form.name == "board.add_reference_image"), "the form asks for the next image");
    let _ = std::fs::remove_dir_all(&dir);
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
