use super::*;
use crate::geom::V2;
use crate::project::drawing_sheet::DrawingSheet;

fn schematic_context() -> SheetContext {
    let mut context = SheetContext::schematic();
    context.default_pen_width = 1524;
    context.kicad_version = Some("10.0.8".into());
    context
}

fn a4() -> PageInfo {
    PageInfo::standard(PageSizeType::A4, false)
}

fn sheet_with(items: &str) -> DrawingSheet {
    let text = format!("(kicad_wks (version 20231118) (generator \"pl_editor\") (generator_version \"10.0\")\n(setup (textsize 1.5 1.5)(linewidth 0.15)(textlinewidth 0.15)\n(left_margin 10)(right_margin 10)(top_margin 10)(bottom_margin 10))\n{items})\n");
    DrawingSheet::parse(&text).expect("test drawing sheet parses")
}

fn texts(items: &[DrawItem]) -> Vec<&DrawText> {
    items.iter().filter_map(|item| if let DrawItem::Text(text) = item { Some(text) } else { None }).collect()
}

#[test]
fn default_sheet_on_a4_matches_the_kicad_svg() {
    let items = build_draw_items(&DrawingSheet::default_sheet(), &a4(), &TitleBlock::default(), &schematic_context());
    let DrawItem::Rect(title_block) = &items[0] else { panic!("the title block frame comes first") };
    assert_eq!((title_block.start, title_block.end, title_block.pen_width), (V2::new(1_770_022, 1_660_072), V2::new(2_850_022, 1_980_072), 1_500), "the frame of the title block");
    let top_ticks = items.iter().filter(|item| matches!(item, DrawItem::Line(line) if line.start.y == 120_000 && line.end.y == 100_000)).count();
    assert_eq!(top_ticks, 5, "the repeat stops where the run leaves the page");
}

#[test]
fn text_variables_resolve_from_page_title_block_and_context() {
    let sheet = sheet_with(
        "(tbtext \"${#}/${##} ${PAPER} ${TITLE} ${COMMENT2} ${SHEETPATH} ${FILENAME} ${LAYER} ${DS_VAR} ${NOPE}\" (name \"\") (pos 5 5))\n(tbtext \"${KICAD_VERSION}\" (name \"\") (pos 5 15))\n",
    );
    let mut context = schematic_context();
    context.page_number = "3".into();
    context.sheet_count = 7;
    context.sheet_path = "/sub/".into();
    context.file_name = "C:\\work\\board.kicad_sch".into();
    context.sheet_layer = "F.Cu".into();
    context.project.text_vars.insert("DS_VAR".into(), "value".into());
    let mut block = TitleBlock { title: "T".into(), ..TitleBlock::default() };
    block.comments[1] = "second ${TITLE}".into();
    let items = build_draw_items(&sheet, &a4(), &block, &context);
    let texts = texts(&items);
    assert_eq!(texts[0].text, "3/7 A4 T second ${TITLE} /sub/ board.kicad_sch F.Cu value ${NOPE}");
    assert_eq!(texts[1].text, "KiCad E.D.A. 10.0.8");
}

#[test]
fn backslash_n_makes_a_multiline_text_and_repeated_labels_count_up() {
    let sheet = sheet_with("(tbtext \"a\\\\nb\" (name \"\") (pos 5 5))\n(tbtext \"A1\" (name \"\") (pos 5 40) (repeat 3) (incry 10) (incrlabel 2))\n");
    let items = build_draw_items(&sheet, &a4(), &TitleBlock::default(), &schematic_context());
    let texts = texts(&items);
    assert_eq!((texts[0].text.as_str(), texts[0].multiline), ("a\nb", true));
    let labels: Vec<_> = texts[1..].iter().map(|text| text.text.as_str()).collect();
    assert_eq!(labels, ["A1", "A3", "A5"]);
}

#[test]
fn bounding_box_shrinks_a_text_and_bold_sets_the_pen_from_the_size() {
    let sheet = sheet_with(
        "(tbtext \"A long line of text for the box\" (name \"\") (pos 5 5) (maxlen 10))\n(tbtext \"Bold\" (name \"\") (pos 5 15) (font (size 2 2) bold))\n",
    );
    let items = build_draw_items(&sheet, &a4(), &TitleBlock::default(), &schematic_context());
    let texts = texts(&items);
    assert!(texts[0].size.x < 15_000, "the width is constrained below the default 1.5 mm");
    assert_eq!((texts[1].size, texts[1].pen_width, texts[1].bold), (V2::new(20_000, 20_000), 4_000, true));
}

#[test]
fn first_page_only_items_depend_on_the_context() {
    let sheet = sheet_with("(line (name \"\") (start 0 0) (end 10 0) (option page1only))\n(line (name \"\") (start 0 5) (end 10 5) (option notonpage1))\n");
    let mut context = schematic_context();
    let first = build_draw_items(&sheet, &a4(), &TitleBlock::default(), &context);
    context.is_first_page = false;
    let later = build_draw_items(&sheet, &a4(), &TitleBlock::default(), &context);
    assert_eq!((first.len(), later.len()), (1, 1));
    assert_ne!(first[0].peer(), later[0].peer());
}

#[test]
fn board_scale_is_one_nanometre() {
    let sheet = sheet_with("(rect (name \"\") (start 0 0 ltcorner) (end 0 0))\n");
    let items = build_draw_items(&sheet, &a4(), &TitleBlock::default(), &SheetContext::board());
    let DrawItem::Rect(rect) = &items[0] else { panic!("one rectangle") };
    assert_eq!((rect.start, rect.end), (V2::new(10_000_000, 10_000_000), V2::new(287_002_200, 200_007_200)));
}

#[test]
fn a_legacy_pngdata_bitmap_reads_its_hex_bytes_and_writes_them_as_base64_data() {
    let png: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let hex: Vec<String> = png.iter().map(|byte| format!("{byte:02X}")).collect();
    let items = format!("(bitmap (name \"logo\") (pos 5 5 ltcorner) (scale 2) (pngdata (data \"{} \") (data \"{} \")))", hex[..4].join(" "), hex[4..].join(" "));
    let sheet = sheet_with(&items);
    let crate::project::drawing_sheet::DsItemKind::Bitmap(bitmap) = &sheet.items.last().expect("the bitmap is in the sheet").kind else { panic!("the item is a bitmap") };
    assert_eq!((bitmap.image.as_slice(), bitmap.scale), (png.as_slice(), 2.0));
    let written = sheet.write();
    assert!(written.contains("(data ") && !written.contains("pngdata"), "the writer uses the data form: {written}");
    let again = DrawingSheet::parse(&written).expect("the written sheet parses");
    let crate::project::drawing_sheet::DsItemKind::Bitmap(again) = &again.items.last().unwrap().kind else { panic!("the item is a bitmap") };
    assert_eq!(again.image.as_slice(), png.as_slice());
}

#[test]
fn a_pngdata_bitmap_keeps_300_dpi_because_kicads_legacy_loader_never_reads_the_resolution() {
    let mut png: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    for (kind, body) in [(b"IHDR", vec![0, 0, 0, 40, 0, 0, 0, 20, 8, 6, 0, 0, 0]), (b"pHYs", vec![0, 0, 0x0a, 0xf0, 0, 0, 0x0a, 0xf0, 1]), (b"IEND", Vec::new())] {
        png.extend((body.len() as u32).to_be_bytes());
        png.extend(kind);
        png.extend(body);
        png.extend([0; 4]);
    }
    let hex: String = png.iter().map(|byte| format!("{byte:02X} ")).collect();
    let sheet = sheet_with(&format!("(bitmap (name \"logo\") (pos 5 5) (scale 1) (pngdata (data \"{hex}\")))"));
    let ppi = |sheet: &DrawingSheet| match &sheet.items.last().unwrap().kind {
        crate::project::drawing_sheet::DsItemKind::Bitmap(bitmap) => bitmap.header().unwrap().ppi,
        _ => panic!("the item is a bitmap"),
    };
    assert_eq!(ppi(&sheet), 300);
    assert_eq!(ppi(&DrawingSheet::parse(&sheet.write()).unwrap()), 71);
}

#[test]
fn a_keyword_without_its_opening_parenthesis_reads_as_the_parenthesised_item_as_kicads_parser_does() {
    let bare = sheet_with("(line (name \"a\") (start 20 20) end 100 20) (linewidth 0.5))\n");
    let plain = sheet_with("(line (name \"a\") (start 20 20) (end 100 20) (linewidth 0.5))\n");
    assert_eq!(bare.write(), plain.write());
    let text = "(kicad_wks (version 20231118) (setup (textsize 1.5 1.5)(linewidth 0.15)(textlinewidth 0.15)(left_margin 10)(right_margin 10)(top_margin 10)(bottom_margin 10))\n(line (name \"a\") (start 20 20) end 100 20 (linewidth 0.5)))\n";
    assert!(DrawingSheet::parse(text).is_err(), "a coordinate that is followed by a list is an error in KiCad too");
}

#[test]
fn a_bare_font_flag_and_a_quoted_keyword_stay_as_they_are() {
    let sheet = sheet_with("(tbtext \"end line\" (name \"t\") (pos 5 5) (font (size 1 1) bold italic))\n");
    let written = sheet.write();
    assert!(written.contains("end line") && written.contains("bold") && written.contains("italic"), "{written}");
    assert_eq!(DrawingSheet::parse(&written).unwrap().write(), written);
}
