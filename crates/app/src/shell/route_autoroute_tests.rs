use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::pcb::track::BoardTrack;
use serde_json::json;

use super::tools::{self, Active};
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn a_connection_that_autoroute_could_not_finish_is_handed_to_the_router_and_escape_ends_the_hand_over() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let track = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board
            .tracks
            .iter()
            .find_map(|t| match t {
                BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
                _ => None,
            })
            .expect("the board has a horizontal track")
    };
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
    let at = s.engine.as_ref().unwrap().design().connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left a connection").source_pos;
    s.last_output = json!({ "routed": 0, "failed": [{ "net": "n", "at": [at.x, at.y], "reason": "no way" }] });
    tools::finish_failed_autoroute(&mut s);
    assert!(matches!(&s.tools.active, Some(Active::Route(route)) if route.looping() && route.routing()), "the router waits for the hand to finish the connection");
    tools::cancel(&mut s);
    assert!(s.tools.active.is_none(), "Escape ends the hand over");
}
