use rune::TextEdit;

use super::keymap::Action;
use super::palette::{self, Target};
use super::{State, View};

const QUERIES: [(View, &str, Option<Action>); 30] = [
    (View::Schematic, "assign footprints", Some(Action::AssignFootprints)),
    (View::Schematic, "annotate", Some(Action::Annotate)),
    (View::Schematic, "erc", Some(Action::RunErc)),
    (View::Schematic, "electrical rules", Some(Action::RunErc)),
    (View::Schematic, "place symbol", Some(Action::PlaceSymbol)),
    (View::Schematic, "add symbol", Some(Action::PlaceSymbol)),
    (View::Schematic, "wire", Some(Action::DrawWires)),
    (View::Schematic, "rotate", Some(Action::Rotate)),
    (View::Schematic, "netlist", Some(Action::ExportNetlist)),
    (View::Schematic, "bill of materials", None),
    (View::Schematic, "properties", None),
    (View::Board, "update pcb", None),
    (View::Board, "route", None),
    (View::Board, "drc", Some(Action::RunDrc)),
    (View::Board, "design rules", None),
    (View::Board, "plot", Some(Action::Plot)),
    (View::Board, "gerber", None),
    (View::Board, "drill", Some(Action::GenerateDrill)),
    (View::Board, "fill zones", None),
    (View::Board, "move", Some(Action::Move)),
    (View::Board, "board setup", Some(Action::BoardSetup)),
    (View::Board, "3d", None),
    (View::Board, "step", Some(Action::ExportStep)),
    (View::Board, "find", Some(Action::Find)),
    (View::Board, "delete", Some(Action::Delete)),
    (View::Board, "undo", Some(Action::Undo)),
    (View::Board, "save", Some(Action::Save)),
    (View::Board, "zoom fit", None),
    (View::Board, "open project", Some(Action::OpenProject)),
    (View::Board, "new project", Some(Action::NewProject)),
];

fn first(s: &mut State, view: View, query: &str) -> palette::Hit {
    s.set_view(view);
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new(query);
    palette::hits(s).into_iter().next().unwrap_or_else(|| panic!("{query:?} finds nothing"))
}

#[test]
fn the_thirty_common_queries_rank_the_tool_a_person_wants_first_and_never_an_engine_form() {
    let mut s = State::blank();
    let mut wrong = Vec::new();
    for (view, query, wanted) in QUERIES {
        let hit = first(&mut s, view, query);
        let fine = match (wanted, &hit.target) {
            (Some(action), Target::Command(got)) => *got == action,
            (None, Target::Command(_)) => true,
            _ => false,
        };
        if !fine {
            wrong.push(format!("{view:?} {query:?}: {:?} {:?} ({})", hit.target, hit.label, hit.meta));
        }
    }
    assert!(wrong.is_empty(), "first rows that a person does not want:\n{}", wrong.join("\n"));
}

#[test]
fn an_engine_command_stays_reachable_after_the_human_commands_and_names_no_engine_identifier() {
    let mut s = State::blank();
    s.set_view(View::Schematic);
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new(">assign footprints");
    let hits = palette::hits(&s);
    let engine = hits.iter().position(|hit| matches!(hit.target, Target::Engine(_))).expect("the engine command is still listed under >");
    let human = hits.iter().rposition(|hit| matches!(hit.target, Target::Command(_))).expect("a human command matches");
    assert!(human < engine, "{:?}", hits.iter().map(|hit| &hit.label).collect::<Vec<_>>());
    assert!(hits.iter().all(|hit| !hit.meta.contains("symbol.") && !hit.meta.contains("eeschema.")), "{:?}", hits.iter().map(|hit| &hit.meta).collect::<Vec<_>>());
}

#[test]
fn the_menu_search_lists_no_command_that_kelvin_does_not_have() {
    let mut s = State::blank();
    s.set_view(View::Board);
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new("/rescue");
    assert!(palette::hits(&s).iter().all(|hit| !matches!(hit.target, Target::Menu(_))));
}
