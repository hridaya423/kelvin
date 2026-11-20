use super::dxf::DxfImportUnits;
use super::import_dxf;
use super::pcb::PcbImporter;
use crate::pcb::layer::DWGS_USER;
use crate::pcb::shape::ShapeType;

fn import(text: &str, unit: DxfImportUnits) -> PcbImporter {
    let mut importer = PcbImporter::new(DWGS_USER);
    importer.line_width_mm = 0.2;
    import_dxf(text.as_bytes(), 1.0, &mut importer, unit);
    importer
}

const MM: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
const END: &str = "0\nENDSEC\n0\nEOF\n";

fn file(entities: &str) -> String {
    format!("{MM}{entities}{END}")
}

#[test]
fn a_line_is_flipped_in_y_and_takes_the_default_width() {
    let importer = import(&file("0\nLINE\n8\n0\n10\n1.0\n20\n2.0\n11\n4.0\n21\n6.0\n"), DxfImportUnits::Inch);
    assert_eq!(importer.items.len(), 1);
    let line = &importer.items[0];
    assert_eq!(line.base.shape, ShapeType::Segment);
    assert_eq!((line.base.start.x, line.base.start.y, line.base.end.x, line.base.end.y), (1_000_000, -2_000_000, 4_000_000, -6_000_000));
    assert_eq!(line.base.stroke.width, 200_000);
}

#[test]
fn the_units_of_the_header_win_over_the_units_asked_for() {
    let inch = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n1.0\n";
    let importer = import(&format!("{inch}{END}"), DxfImportUnits::Mm);
    assert_eq!(importer.items.len(), 1);
    assert_eq!(importer.items[0].base.shape, ShapeType::Circle);
    assert_eq!(importer.items[0].base.end.x - importer.items[0].base.start.x, 25_400_000);
}

#[test]
fn a_file_without_units_uses_the_chosen_unit() {
    let text = format!("0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n1.0\n{END}");
    let importer = import(&text, DxfImportUnits::Cm);
    assert_eq!(importer.items[0].base.end.x - importer.items[0].base.start.x, 10_000_000);
}

#[test]
fn a_closed_light_weight_polyline_becomes_one_segment_for_each_side() {
    let importer = import(&file("0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n"), DxfImportUnits::Mm);
    assert_eq!(importer.items.len(), 4);
    assert!(importer.items.iter().all(|item| item.base.shape == ShapeType::Segment));
}

#[test]
fn a_bulge_makes_an_arc() {
    let importer = import(&file("0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1.0\n10\n10\n20\n0\n"), DxfImportUnits::Mm);
    assert_eq!(importer.items.len(), 1);
    assert_eq!(importer.items[0].base.shape, ShapeType::Arc);
}

#[test]
fn an_insert_places_a_copy_of_its_block_and_the_block_alone_places_nothing() {
    let block = "0\nBLOCK\n2\nB\n70\n0\n10\n0\n20\n0\n30\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n0\n0\nENDBLK\n";
    let alone = import(&file(block), DxfImportUnits::Mm);
    assert!(alone.items.is_empty());
    let inserted = import(&file(&format!("{block}0\nINSERT\n8\n0\n2\nB\n10\n10\n20\n5\n")), DxfImportUnits::Mm);
    assert_eq!(inserted.items.len(), 1);
    let line = &inserted.items[0].base;
    assert_eq!((line.start.x, line.start.y, line.end.x, line.end.y), (10_000_000, -5_000_000, 11_000_000, -5_000_000));
}

#[test]
fn a_point_is_a_small_filled_circle() {
    let importer = import(&file("0\nPOINT\n8\n0\n10\n3\n20\n4\n"), DxfImportUnits::Mm);
    assert_eq!(importer.items.len(), 1);
    assert_eq!(importer.items[0].base.shape, ShapeType::Circle);
    assert_eq!(importer.items[0].base.end.x - importer.items[0].base.start.x, 10_000);
}

#[test]
fn a_full_ellipse_makes_beziers_and_a_round_one_makes_a_circle() {
    let ellipse = import(&file("0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307179586\n"), DxfImportUnits::Mm);
    assert_eq!(ellipse.items.len(), 4);
    assert!(ellipse.items.iter().all(|item| item.base.shape == ShapeType::Bezier));
    let round = import(&file("0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n40\n1.0\n41\n0\n42\n0\n"), DxfImportUnits::Mm);
    assert_eq!(round.items.len(), 1);
    assert_eq!(round.items[0].base.shape, ShapeType::Circle);
}
