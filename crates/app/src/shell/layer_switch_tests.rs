use std::path::Path;

use super::keymap::Action;
use super::{LayerId, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board_of(directory: &Path, inner: bool) -> Option<State> {
    let source = Path::new(PIC).parent().filter(|source| source.is_dir())?;
    let _ = std::fs::remove_dir_all(directory);
    std::fs::create_dir_all(directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    if inner {
        let file = directory.join("pic_programmer.kicad_pcb");
        let text = std::fs::read_to_string(&file).unwrap();
        let top = "(0 \"F.Cu\" signal \"top_layer\")";
        assert!(text.contains(top));
        std::fs::write(&file, text.replacen(top, &format!("{top}\n\t\t(4 \"In1.Cu\" signal)\n\t\t(6 \"In2.Cu\" signal)"), 1)).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn switch_to_inner_layer_selects_the_layer_when_the_board_has_it_and_keeps_the_layer_otherwise() {
    let directory = std::env::temp_dir().join(format!("kelvin-layer-inner-{}", std::process::id()));
    let Some(mut four) = board_of(&directory, true) else { return crate::test_skip::skipped() };
    assert_eq!(four.doc.active_layer, LayerId::F_CU);
    four.run(Action::LayerInner(1));
    assert_eq!(four.doc.active_layer, LayerId(4), "In1.Cu is a layer of the four layer board");
    four.run(Action::LayerInner(2));
    assert_eq!(four.doc.active_layer, LayerId(6));
    four.run(Action::LayerInner(3));
    assert_eq!(four.doc.active_layer, LayerId(6), "the board has no In3.Cu");
    four.run(Action::LayerBottom);
    four.run(Action::LayerInner(30));
    assert_eq!(four.doc.active_layer, LayerId::B_CU, "the board has no In30.Cu");
    let mut two = board_of(&directory, false).unwrap();
    two.run(Action::LayerInner(1));
    assert_eq!(two.doc.active_layer, LayerId::F_CU, "a two layer board has no inner layer");
    let _ = std::fs::remove_dir_all(&directory);
}
