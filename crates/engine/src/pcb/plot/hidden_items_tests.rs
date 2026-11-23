use std::sync::atomic::{AtomicUsize, Ordering};

use crate::jobs::ExportPcbPdf;
use crate::pcb::board::Board;
use crate::pcb::write_board;
use crate::settings::layer_ids::{LAYER_FP_REFERENCES, LAYER_PADS, LAYER_TRACKS, LAYER_VIAS, LAYER_ZONES};

use super::jobs::run_print_pdf;

const PARTS: &str = r#"
  (net 1 "N1")
  (footprint "R" (layer "F.Cu") (uuid "dddddddd-0000-4000-8000-000000000001") (at 10 10)
    (property "Reference" "R1" (at 0 -2 0) (layer "F.SilkS") (uuid "dddddddd-0000-4000-8000-000000000002") (effects (font (size 1 1) (thickness 0.15))))
    (property "Value" "10k" (at 0 2 0) (layer "F.Fab") (uuid "dddddddd-0000-4000-8000-000000000003") (effects (font (size 1 1) (thickness 0.15))))
    (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu" "F.Mask" "F.Paste") (net 1 "N1") (uuid "dddddddd-0000-4000-8000-000000000004")))
  (segment (start 10 10) (end 20 10) (width 0.25) (layer "F.Cu") (net 1) (uuid "dddddddd-0000-4000-8000-000000000005"))
  (via (at 20 10) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (net 1) (uuid "dddddddd-0000-4000-8000-000000000006"))
"#;

fn plotted(hidden: &[i32]) -> String {
    static COPIES: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("kelvin-hidden-items-{}-{}", std::process::id(), COPIES.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).unwrap();
    let text = write_board(&Board::default());
    let end = text.rfind(')').unwrap();
    let board = dir.join("made.kicad_pcb");
    std::fs::write(&board, format!("{}{PARTS}{}", &text[..end], &text[end..])).unwrap();
    let out = dir.join("made.pdf");
    let mut job = ExportPcbPdf::default();
    job.plot.filename = board.to_string_lossy().into_owned();
    job.plot.arg_layers = Some("F.Cu,F.SilkS".into());
    job.pdf_single = true;
    job.base.output_path = out.to_string_lossy().into_owned();
    assert_eq!(run_print_pdf(&job, hidden).code, 0);
    let bytes = std::fs::read(&out).expect("the PDF is written");
    let written = String::from_utf8_lossy(&bytes).lines().filter(|line| !line.starts_with("/CreationDate")).collect::<Vec<_>>().join("\n");
    let _ = std::fs::remove_dir_all(&dir);
    written.lines().filter(|line| !line.starts_with("<title>")).collect::<Vec<_>>().join("
")
}

#[test]
fn an_item_class_that_the_objects_tab_hides_is_left_out_of_the_print_and_the_others_stay() {
    let all = plotted(&[]);
    assert_eq!(plotted(&[]), all);
    let classes = [LAYER_PADS, LAYER_TRACKS, LAYER_VIAS, LAYER_FP_REFERENCES];
    let without: Vec<String> = classes.iter().map(|&class| plotted(&[class])).collect();
    for (index, text) in without.iter().enumerate() {
        assert_ne!(text, &all, "class {} changes the print", classes[index]);
        assert!(text.len() < all.len(), "class {} leaves something out", classes[index]);
        for other in &without[..index] {
            assert_ne!(text, other);
        }
    }
    let nothing = plotted(&[LAYER_PADS, LAYER_TRACKS, LAYER_VIAS, LAYER_FP_REFERENCES, LAYER_ZONES]);
    assert!(without.iter().all(|text| nothing.len() < text.len()));
}
