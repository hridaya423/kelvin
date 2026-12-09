use super::{Block, blocks};

fn lines(text: &[&str]) -> Vec<String> {
    text.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn the_report_lines_become_blocks_with_the_markup_of_kicads_report_box() {
    let parsed = blocks(&lines(&[
        "<h7>Clearance resolution for:</h7>",
        "<ul><li>Layer F.Cu</li><li>Track [<no net>] on F.Cu</li></ul>",
        "",
        "",
        "Checking netclass &apos;Default&apos; clearance: 0.2000 mm.",
        "The library is not included in the current configuration.&nbsp;&nbsp;&nbsp<a href='$CONFIG'>Manage Footprint Libraries</a>",
        "",
    ]));
    assert_eq!(
        parsed,
        [
            Block::Heading("Clearance resolution for:".into()),
            Block::Item("Layer F.Cu".into()),
            Block::Item("Track [] on F.Cu".into()),
            Block::Gap,
            Block::Text("Checking netclass 'Default' clearance: 0.2000 mm.".into()),
            Block::Link { before: "The library is not included in the current configuration.".into(), label: "Manage Footprint Libraries".into(), target: "CONFIG".into() },
        ]
    );
}

#[test]
fn the_slider_fades_the_board_footprint_above_the_middle_and_the_library_footprint_below_it_as_kicad_does() {
    use super::forced_transparency;
    assert_eq!(forced_transparency(0), [0, 100]);
    assert_eq!(forced_transparency(25), [0, 50]);
    assert_eq!(forced_transparency(50), [0, 0]);
    assert_eq!(forced_transparency(75), [50, 0]);
    assert_eq!(forced_transparency(100), [100, 0]);
}

#[test]
fn a_forced_transparency_takes_its_share_off_the_alpha_of_the_color() {
    use kelvin_engine::settings::layer_ids::F_SILKS;
    use kelvin_render::pcb::{ItemClass, Paint, Palette, RenderSettings};
    let settings = RenderSettings::new(Palette::Kelvin);
    let paint = |transparency| Paint { layer: F_SILKS, class: ItemClass::Other, inactive: false, opaque: false, net_color: 0, transparency };
    let full = settings.get_color(paint(0)).a;
    assert!(full > 0.0);
    assert!((settings.get_color(paint(50)).a - full * 0.5).abs() < 1e-9);
    assert_eq!(settings.get_color(paint(100)).a, 0.0);
}
