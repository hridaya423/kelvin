// Port of KiCad 10.0.8 qa/tests/common/test_markup_parser.cpp, test_kicad_stroke_font.cpp, test_text_attributes.cpp and test_eda_text.cpp.
use std::cmp::Ordering;

use kelvin_engine::font::markup::{parse, Node, NodeKind};
use kelvin_engine::font::{get_font, Angle, HAlign, TextAttributes, VAlign, KICAD_FONT_NAME};
use kelvin_engine::font::attributes::TextStyle;
use kelvin_engine::font::layout::Placement;
use kelvin_engine::geom::V2;

fn node_to_string(node: &Node, out: &mut String) {
    out.push_str(" {");
    match node.kind {
        NodeKind::Overbar => out.push_str("OVER"),
        NodeKind::Subscript => out.push_str("SUB"),
        NodeKind::Superscript => out.push_str("SUP"),
        _ => {}
    }
    if node.has_content() {
        out.push_str(&format!("'{}'", node.text()));
    }
    for child in &node.children {
        node_to_string(child, out);
    }
    out.push_str("} ");
}

#[test]
fn markup_parse() {
    let cases = [
        ("A normal string", " { {'A normal string'} } "),
        ("_{A subscript String}", " { {SUB {'A subscript String'} } } "),
        ("^{A superscript String}", " { {SUP {'A superscript String'} } } "),
        ("~{An overbar String}", " { {OVER {'An overbar String'} } } "),
        ("~{An incomplete markup", " { {'~{An incomplete markup'} } "),
        ("A string ~{overbar}", " { {'A string '}  {OVER {'overbar'} } } "),
        ("A string ~{incomplete markup", " { {'A string ~{incomplete markup'} } "),
        ("A string ~{overbar} ~{incomplete markup", " { {'A string '}  {OVER {'overbar'} }  {' ~{incomplete markup'} } "),
        ("A string ~{incomplete markup ~{overbar}", " { {'A string ~{incomplete markup '}  {OVER {'overbar'} } } "),
    ];
    for (input, expected) in cases {
        let mut result = String::new();
        node_to_string(&parse(input), &mut result);
        assert_eq!(result, expected, "{input}");
    }
}

fn stroke_font() -> kelvin_engine::font::Font {
    get_font("", false, false, &[])
}

fn placement() -> Placement {
    Placement { size: V2::new(1000, 1000), angle: Angle::ZERO, mirror: false, origin: V2::ZERO }
}

fn advance(text: &str) -> i32 {
    stroke_font().get_text_as_glyphs(None, text, &placement(), V2::ZERO, TextStyle(0)).next.x
}

#[test]
fn overbar_multiple_spaces_width() {
    let space = advance(" ");
    assert!(space > 0);
    assert!(advance("     ") > space);
    let cases = ["~{     }", "A ~{     }", "A ~{  B  }", "~{     } end", "/~{     }", "_{     }", "^{     }"];
    for input in cases {
        let broken = stroke_font().linebreak_text(input, 100_000, V2::new(1000, 1000), 0, false, false);
        assert_eq!(broken, input);
    }
}

#[test]
fn stroke_font_tab_check() {
    let cases = [
        ("v34_STM23G491\t\tController STM32\t(column 3)", "v34_LPC1758\t\t\tController NXP\t\t(column 3)"),
        ("1\td9c1892a\t\t\tMOLEX\t\t\t1053071202\t\t\t\t\t12\t\tCONNECTOR", "REF\tPART NUMBER\t\t\tMANUFACTURER\tMANUFACTURER PART NUMBER\tQTY\t\tCONNECTOR"),
        ("5\tC-000208\t\t\tMCMASTER/CARR\t8054T13 BLUE\t\t\t\t3960MM\tCONNECTOR", "REF\tPART NUMBER\t\t\tMANUFACTURER\tMANUFACTURER PART NUMBER\tQTY\t\tCONNECTOR"),
        ("0\t\t\t\tlinvA\t\t\tL", "3\t\t\t\tlloadA\t\t\tL"),
        ("6\t\t\t\tVpccA\t\t\tL", "14\t\t\t\t--\t\t\t\tL"),
    ];
    for (first, second) in cases {
        assert_eq!(advance(first), advance(second), "{first:?} and {second:?}");
    }
}

#[test]
fn text_attributes_compare() {
    let mut a = TextAttributes::default();
    let mut b = TextAttributes::default();
    assert_eq!(a.compare(&b), Ordering::Equal);

    a.font_name = KICAD_FONT_NAME.to_string();
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.font_name.clear();
    b.font_name = KICAD_FONT_NAME.to_string();
    assert_eq!(a.compare(&b), Ordering::Less);
    b.font_name.clear();

    a.halign = HAlign::Right;
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.halign = HAlign::Center;
    b.halign = HAlign::Right;
    assert_eq!(a.compare(&b), Ordering::Less);
    b.halign = HAlign::Center;

    a.valign = VAlign::Bottom;
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.valign = VAlign::Center;
    b.valign = VAlign::Bottom;
    assert_eq!(a.compare(&b), Ordering::Less);
    b.valign = VAlign::Center;

    a.angle = Angle::from_degrees(90.0);
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.angle = Angle::from_degrees(0.0);
    b.angle = Angle::from_degrees(90.0);
    assert_eq!(a.compare(&b), Ordering::Less);
    b.angle = Angle::from_degrees(0.0);

    a.stroke_width = 1;
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.stroke_width = 0;
    b.stroke_width = 1;
    assert_eq!(a.compare(&b), Ordering::Less);
    b.stroke_width = 0;

    macro_rules! flag {
        ($field:ident) => {
            a.$field = true;
            assert_eq!(a.compare(&b), Ordering::Greater, stringify!($field));
            a.$field = false;
            b.$field = true;
            assert_eq!(a.compare(&b), Ordering::Less, stringify!($field));
            b.$field = false;
        };
    }
    flag!(italic);
    flag!(bold);
    flag!(underlined);
    flag!(mirrored);

    b.multiline = false;
    assert_eq!(a.compare(&b), Ordering::Greater);
    b.multiline = true;
    a.multiline = false;
    assert_eq!(a.compare(&b), Ordering::Less);
    a.multiline = true;

    a.size.x = 1;
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.size.x = 0;
    b.size.x = 1;
    assert_eq!(a.compare(&b), Ordering::Less);
    b.size.x = 0;

    flag!(keep_upright);
}

#[test]
fn eda_text_compare() {
    use kelvin_engine::font::TextItem;
    let item = |text: &str, x: i32, y: i32| TextItem { shown_text: text.to_string(), draw_pos: V2::new(x, y), attributes: TextAttributes::default() };
    let mut a = item("", 0, 0);
    let mut b = item("", 0, 0);
    assert_eq!(a.compare(&b), Ordering::Equal);
    a.shown_text = "A".into();
    assert_eq!(a.compare(&b), Ordering::Greater);
    b.shown_text = "B".into();
    assert_eq!(a.compare(&b), Ordering::Less);
    a.shown_text = "B".into();
    a.draw_pos = V2::new(1, 0);
    assert_eq!(a.compare(&b), Ordering::Greater);
    a.draw_pos = V2::new(-1, 0);
    assert_eq!(a.compare(&b), Ordering::Less);
    a.draw_pos = V2::new(0, 0);
    b.draw_pos = V2::new(0, 1);
    assert_eq!(a.compare(&b), Ordering::Less);
    b.draw_pos = V2::new(0, -1);
    assert_eq!(a.compare(&b), Ordering::Greater);
}

#[test]
fn outline_interline_ignores_face_height_ratio() {
    use kelvin_engine::font::Metrics;
    let font = get_font("Arial", false, false, &[]);
    if font.is_stroke() {
        eprintln!("Arial is not installed: skipping");
        return;
    }
    let metrics = Metrics::DEFAULT;
    let glyph_height = 10_000.0;
    assert!((font.interline(glyph_height, &metrics) - metrics.interline(glyph_height)).abs() < 1e-6);
}
