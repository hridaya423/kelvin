use rune::TextEdit;

use crate::shell::State;

fn open_on_sheet(s: &mut State) {
    s.set_view(crate::shell::View::Schematic);
    s.open_lib_links();
}

pub fn open(s: &mut State) {
    open_on_sheet(s);
}

pub fn orphans(s: &mut State) {
    open_on_sheet(s);
    let Some(links) = s.lib_links.as_mut() else { return };
    let Some(first) = links.rows.first_mut() else { return };
    first.orphan = true;
    first.candidates = vec!["Device:R".to_owned(), "Device_Extra:R".to_owned()];
    s.lib_links_map_orphans();
}

pub fn edited(s: &mut State) {
    open_on_sheet(s);
    let Some(links) = s.lib_links.as_mut() else { return };
    if let Some(row) = links.rows.get_mut(1) {
        row.new = TextEdit::new("Device:R_Small");
    }
    links.update_fields = true;
}

pub fn invalid(s: &mut State) {
    open_on_sheet(s);
    let Some(links) = s.lib_links.as_mut() else { return };
    if let Some(row) = links.rows.first_mut() {
        row.new = TextEdit::new("Nowhere:R");
    }
    s.lib_links_ok();
}

