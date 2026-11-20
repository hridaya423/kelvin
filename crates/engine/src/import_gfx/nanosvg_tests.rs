use super::nanosvg::{parse, FillRule, Paint};

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn a_rect_in_millimetres_keeps_its_size_and_becomes_a_closed_path() {
    let svg = br##"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="2" y="3" width="4" height="5" fill="#ff0000" stroke="none"/></svg>"##;
    let image = parse(svg, "mm", 96.0);
    assert!(near(image.width, 10.0 / 25.4 * 96.0), "{}", image.width);
    assert_eq!(image.shapes.len(), 1);
    let shape = &image.shapes[0];
    assert_eq!((shape.fill, shape.stroke, shape.fill_rule, shape.visible), (Paint::Color(0xff00_00ff), Paint::None, FillRule::NonZero, true));
    assert_eq!(shape.paths.len(), 1);
    let path = &shape.paths[0];
    assert!(path.closed);
    assert_eq!(path.pts.len() / 2, 13);
    assert!(near(path.pts[0], 2.0));
    let expected = [2.0, 3.0, 6.0, 8.0];
    assert!(shape.bounds.iter().zip(expected).all(|(a, b)| near(*a, b)), "{:?}", shape.bounds);
}

#[test]
fn a_path_takes_its_stroke_dashes_and_the_reverse_order_of_subpaths() {
    let svg = br##"<svg width="20" height="20"><path d="M0 0 L10 0 M0 5 L10 5" stroke="#000" stroke-width="2" stroke-dasharray="1 1" fill="none"/></svg>"##;
    let image = parse(svg, "px", 96.0);
    let shape = &image.shapes[0];
    assert_eq!((shape.fill, shape.stroke_dash_count), (Paint::None, 2));
    assert!(near(shape.stroke_width, 2.0));
    assert_eq!(shape.paths.len(), 2);
    assert!(near(shape.paths[0].pts[1], 5.0), "the last subpath comes first: {:?}", shape.paths[0].pts);
}

#[test]
fn a_group_transform_and_a_class_style_apply() {
    let svg = br##"<svg width="100" height="100"><style>.a { fill: #00ff00; }</style><g transform="translate(10 20) scale(2)"><circle class="a" cx="5" cy="5" r="5"/></g></svg>"##;
    let image = parse(svg, "px", 96.0);
    let shape = &image.shapes[0];
    assert_eq!(shape.fill, Paint::Color(0xff00_ff00));
    let expected = [10.0, 20.0, 30.0, 40.0];
    assert!(shape.bounds.iter().zip(expected).all(|(a, b)| near(*a, b)), "{:?}", shape.bounds);
}
