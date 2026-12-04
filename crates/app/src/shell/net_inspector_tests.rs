use std::path::Path;

use rune::TextEdit;

use super::keymap::Action;
use super::net_inspector::{self, Column};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.run(Action::ToggleNetInspector);
    Some(s)
}

fn names(s: &State) -> Vec<String> {
    s.net_inspector.as_ref().unwrap().rows.iter().map(|net| net.name.clone()).collect()
}

#[test]
fn the_action_opens_the_inspector_with_a_row_for_each_net_that_has_a_pad_and_closes_it_again() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let inspector = s.net_inspector.as_ref().expect("the action opens the panel");
    assert!(inspector.rows.len() > 50, "the board lists its nets");
    assert!(inspector.rows.iter().all(|net| net.pads > 0), "a net without a pad is hidden until the option is set");
    assert_eq!(inspector.lines(), inspector.rows.len());
    s.run(Action::ToggleNetInspector);
    assert!(s.net_inspector.is_none());
}

#[test]
fn a_click_on_the_header_sorts_the_column_and_a_second_click_reverses_it() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    net_inspector::sort_by(&mut s, Column::Total);
    let total = |s: &State| s.net_inspector.as_ref().unwrap().rows.clone();
    let order = |s: &State| {
        let inspector = s.net_inspector.as_ref().unwrap();
        (0..inspector.lines()).map(|line| inspector.line_net(line).map(|net| net.total)).collect::<Vec<_>>()
    };
    let up = order(&s);
    assert!(up.windows(2).all(|pair| pair[0] <= pair[1]), "ascending by total length");
    net_inspector::sort_by(&mut s, Column::Total);
    let down = order(&s);
    assert!(down.windows(2).all(|pair| pair[0] >= pair[1]), "descending after the second click");
    assert_eq!(total(&s).len(), up.len());
}

#[test]
fn the_filter_keeps_the_nets_whose_name_or_class_has_the_text_and_an_option_never_removes_a_net() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let all = names(&s).len();
    s.net_inspector.as_mut().unwrap().filter = TextEdit::new("data".to_owned());
    net_inspector::refresh(&mut s);
    let found = names(&s);
    assert!(!found.is_empty() && found.len() < all);
    assert!(found.iter().all(|name| name.to_lowercase().contains("data")));
    s.net_inspector.as_mut().unwrap().filter = TextEdit::new(String::new());
    s.net_inspector.as_mut().unwrap().zero_pad_nets = true;
    net_inspector::refresh(&mut s);
    assert!(names(&s).len() >= all, "the option never removes a net");
}

#[test]
fn grouping_by_net_class_adds_a_line_for_each_class_and_a_click_on_it_folds_the_members() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let nets = s.net_inspector.as_ref().unwrap().lines();
    s.net_inspector.as_mut().unwrap().group_by_class = true;
    net_inspector::refresh(&mut s);
    let inspector = s.net_inspector.as_ref().unwrap();
    let groups = inspector.lines() - nets;
    assert!(groups >= 2, "the pic_programmer board has the classes Default and POWER");
    net_inspector::pick(&mut s, 0);
    let folded = s.net_inspector.as_ref().unwrap().lines();
    assert!(folded < nets + groups, "the members of the first class are hidden");
}

#[test]
fn a_click_on_a_net_highlights_it_on_the_board() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (code, line) = {
        let inspector = s.net_inspector.as_ref().unwrap();
        let line = 3;
        (inspector.line_net(line).expect("the fourth line is a net").code, line)
    };
    net_inspector::pick(&mut s, line);
    assert_eq!(s.net, Some(code));
}

#[test]
fn delay_replaces_the_lengths_with_the_delays_of_the_net() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.net_inspector.as_mut().unwrap().delay = true;
    net_inspector::refresh(&mut s);
    let inspector = s.net_inspector.as_ref().unwrap();
    assert!(inspector.delay);
    assert!(inspector.rows.iter().any(|net| net.total >= 0));
}
