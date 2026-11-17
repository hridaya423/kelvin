use super::*;
use std::path::PathBuf;

fn corpus_dir() -> PathBuf {
    PathBuf::from(std::env::var("KELVIN_SPECCTRA_CORPUS").unwrap_or_else(|_| "D:/kelvin/oracle/specctra/dsn".to_string()))
}

fn files_with_extension(dir: &std::path::Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    files.sort();
    files
}

fn first_difference(expected: &str, actual: &str) -> String {
    let line = expected.lines().zip(actual.lines()).position(|(a, b)| a != b).unwrap_or_else(|| expected.lines().count().min(actual.lines().count()));
    format!(
        "line {}:\n  expected: {:?}\n  actual:   {:?}",
        line + 1,
        expected.lines().nth(line),
        actual.lines().nth(line)
    )
}

/// Every DSN file that KiCad wrote must come back byte for byte. KiCad writes `\r\n` on Windows.
#[test]
fn kicad_dsn_files_round_trip() {
    let files = files_with_extension(&corpus_dir(), "dsn");
    let mut identical = 0;
    let mut failures = Vec::new();

    for path in &files {
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        let crlf = text.contains("\r\n");
        let mut db = SpecctraDb::default();

        let result = db.load_pcb(&text).map(|()| db.export_pcb().unwrap());
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match result {
            Ok(written) => {
                let written = if crlf { written.replace('\n', "\r\n") } else { written };
                if written == text {
                    identical += 1;
                } else {
                    failures.push(format!("{name}: {}", first_difference(&text, &written)));
                }
            }
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }

    println!("specctra dsn round trip: {} files, {} identical, {} failed", files.len(), identical, failures.len());
    for failure in &failures {
        println!("  {failure}");
    }
    assert!(failures.is_empty());
}

/// Written by hand after the grammar in `specctra.cpp` (`doSESSION`, `doROUTE`, `doNET_OUT`, `doWIRE`, `doWIRE_VIA`, `doPLACEMENT`, `doWAS_IS`), in the layout that Freerouting writes.
const SESSION: &str = "(session board.ses
  (base_design board.dsn)
  (placement
    (resolution um 10)
    (component Footprints:R_0603
      (place R1 1000 -2000 front 90)
      (place R2 3000 -4000 back 0)
    )
  )
  (was_is
    (pins U1-1 U2-3)
  )
  (routes
    (resolution um 10)
    (parser
      (string_quote \")
      (space_in_quoted_tokens on)
      (host_cad \"Freerouting\")
      (host_version \"1.9\")
    )
    (library_out
      (padstack \"Via[0-1]_800:400_um\"
        (shape (circle F.Cu 800))
        (shape (circle B.Cu 800))
        (attach off)
      )
    )
    (network_out
      (net GND
        (wire
          (path F.Cu 250  100 200  300 200  300 400)
          (type route)
        )
        (via \"Via[0-1]_800:400_um\" 300 400)
      )
      (net \"Net 2\"
        (wire
          (qarc B.Cu 200  0 0  10 10  10 0)
        )
      )
    )
  )
)
";

#[test]
fn hand_written_session_parses_wires_vias_and_placement() {
    let mut db = SpecctraDb::default();
    db.load_session(SESSION).unwrap();
    let session = db.session.as_ref().unwrap();

    assert_eq!(session.session_id, "board.ses");
    assert_eq!(session.base_design, "board.dsn");

    let placement = session.placement.as_ref().unwrap();
    assert_eq!(placement.unit.unwrap().value, 10);
    let places = &placement.components[0].places;
    assert_eq!(placement.components[0].image_id, "Footprints:R_0603");
    assert_eq!((places[0].component_id.as_str(), places[0].vertex.x, places[0].vertex.y, places[0].rotation), ("R1", 1000.0, -2000.0, 90.0));
    assert_eq!(places[1].side, tokens::T::back);

    let pair = &session.was_is.as_ref().unwrap().pin_pairs[0];
    assert_eq!((pair.was.component_id.as_str(), pair.was.pin_id.as_str(), pair.is.component_id.as_str(), pair.is.pin_id.as_str()), ("U1", "1", "U2", "3"));

    let route = session.route.as_ref().unwrap();
    assert_eq!(route.parser.as_ref().unwrap().host_cad, "Freerouting");
    let library = route.library.as_ref().unwrap();
    assert_eq!(library.padstacks[0].padstack_id, "Via[0-1]_800:400_um");
    assert_eq!(library.padstacks[0].kids.len(), 2);

    let gnd = &route.net_outs[0];
    assert_eq!(gnd.net_id, "GND");
    let model::ShapeDescriptor::Path(path) = gnd.wires[0].shape.as_ref().unwrap() else { panic!("a path") };
    assert_eq!(path.layer_id, "F.Cu");
    assert_eq!(path.aperture_width, 250.0);
    assert_eq!(path.points, vec![model::Point::new(100.0, 200.0), model::Point::new(300.0, 200.0), model::Point::new(300.0, 400.0)]);
    assert_eq!(gnd.wires[0].wire_type, tokens::T::route);
    assert_eq!(gnd.wire_vias[0].padstack_id, "Via[0-1]_800:400_um");
    assert_eq!(gnd.wire_vias[0].vertexes, vec![model::Point::new(300.0, 400.0)]);

    let net2 = &route.net_outs[1];
    assert_eq!(net2.net_id, "Net 2");
    let model::ShapeDescriptor::Qarc(qarc) = net2.wires[0].shape.as_ref().unwrap() else { panic!("a qarc") };
    assert_eq!(qarc.vertex[2], model::Point::new(10.0, 0.0));
}

#[test]
fn session_writer_follows_the_kicad_formatter() {
    let mut db = SpecctraDb::default();
    db.load_session(SESSION).unwrap();
    let written = db.export_session().unwrap();
    let expected = "(session board.ses
  (base_design \"board.dsn\")
  (placement
    (resolution um 10)
    (component Footprints:R_0603
      (place R1 1000 -2000 front 90)
      (place R2 3000 -4000 back 0)
    )
  )
  (was_is
    (pins (pin
)
 (pin
)
)
  )
  (route
    (resolution um 10)
    (parser
      (string_quote \")
      (space_in_quoted_tokens on)
      (host_cad \"Freerouting\")
      (host_version \"1.9\")
    )
    (library_out
      (padstack \"Via[0-1]_800:400_um\"
        (shape (circle F.Cu 800))
        (shape (circle B.Cu 800))
        (attach off)
      )
    )
    (network_out
      (net GND
        (wire (path F.Cu 250  100 200  300 200  300 400)(type route))
        (via \"Via[0-1]_800:400_um\"  300 400)
      )
      (net \"Net 2\"
        (wire (qarc B.Cu 200  0 0  10 10  10 0))
      )
    )
  )
)
";
    assert_eq!(written, expected);
}

/// Elements that the KiCad corpus never writes, in the grammar of `specctra.cpp`.
const RARE_ELEMENTS: &str = "(pcb \"test board\"
  (parser (string_quote \") (space_in_quoted_tokens on) (host_cad \"KiCad's Pcbnew\") (host_version \"10.0.8\")
    (constant a b) (routes_include testpoint guides) (wires_include testpoint) (case_sensitive on) (via_rotate_first off))
  (resolution mil 10)
  (unit inch)
  (structure
    (unit mm)
    (layer F.Cu (type signal) (property (index 0)) (direction horizontal) (rule (width 8)) (cost 5 (type length)) (use_net GND VCC))
    (layer B.Cu (type power) (cost forbidden))
    (layer_noise_weight (layer_pair F.Cu B.Cu 0.5))
    (boundary (rect pcb 0 0 100 100))
    (place_boundary (path pcb 0 0 0 100 0 100 100))
    (plane GND (polygon B.Cu 0 0 0 10 0 10 10))
    (region reg1 (rect pcb 0 0 5 5) (region_net GND) (rule (width 6)))
    (keepout \"\" (circle F.Cu 10 5 5))
    (via V1 V2 (spare V3))
    (control (via_at_smd on) (off_grid on))
    (snap_angle fortyfive_degree)
    (rule (width 6) (clearance 4 (type wire_wire)))
    (place_rule (spacing 2))
    (grid via 1 (direction x) (offset 0.5))
    (grid place 2 (image_type smd))
  )
  (placement
    (place_control (flip_style rotate_first))
    (component img1
      (place R1 10 20 front 90 (mirror x) (status added) (logical_part LP) (lock_type position) (PN abc))
      (place R2 30 40 back 0 (property (a b)) (rule (width 3)))
    )
  )
  (library
    (unit um)
    (image img1 (side front) (outline (path signal 0 0 0 10 0)) (pin ps1 (rotate 90) 1 0 0) (pin ps2 2 5 5)
      (rule (width 1)) (place_rule (spacing 1)) (keepout \"\" (rect F.Cu 0 0 1 1)))
    (padstack ps1 (unit um) (shape (rect F.Cu -1 -1 1 1) (connect off) (window (circle F.Cu 5)))
      (attach on (use_via V1)) (rotate off) (absolute on) (rule (width 1)))
  )
  (network
    (net N1 (unassigned) (net_number 3) (pins U1-1 R1-2) (comp_order R1 U1) (type fix) (rule (width 3))
      (layer_rule F.Cu (rule (width 4)))
      (fromto U1-1 R1-2 (type soft) (net N1) (rule (width 2)) (layer_rule F.Cu (rule (width 2)))))
    (class cls N1 N2 (circuit (use_via V1)) (rule (width 5)) (layer_rule F.Cu (rule (width 6)))
      (topology (fromto U1-1 R1-2) (comp_order R1 U1)))
  )
  (wiring
    (resolution um 10)
    (wire (path F.Cu 5 0 0 10 0)(net N1)(turret 2)(type protect)(attr bus)(shield N2)(window (rect F.Cu 0 0 1 1))(connect (terminal pin U1-1))(supply))
    (via V1 5 5 (net N1) (via_number 1) (type fix) (attr virtual_pin vp) (contact F.Cu B.Cu) (supply))
  )
)
";

#[test]
fn rare_elements_reach_a_fixed_point() {
    let mut db = SpecctraDb::default();
    db.load_pcb(RARE_ELEMENTS).unwrap();
    let first = db.export_pcb().unwrap();

    let mut again = SpecctraDb::default();
    again.load_pcb(&first).unwrap_or_else(|error| panic!("{error}\n{first}"));
    assert_eq!(again.export_pcb().unwrap(), first);
    assert_eq!(db.pcb, again.pcb);

    let pcb = db.pcb.as_ref().unwrap();
    let structure = pcb.structure.as_ref().unwrap();
    assert_eq!(structure.layers[0].cost, -5);
    assert_eq!(structure.layers[1].cost, tokens::T::forbidden.dsn_code());
    assert!(structure.place_boundary.is_some());
    assert_eq!(structure.grids.len(), 2);
    assert_eq!(pcb.network.as_ref().unwrap().nets[0].fromtos[0].from_text, "U1-1");
    assert_eq!(pcb.network.as_ref().unwrap().classes[0].circuit, vec!["use_via V1".to_string()]);
    assert_eq!(pcb.library.as_ref().unwrap().images[0].pins[0].rotation, 90.0);
}

#[test]
fn lexer_splits_pin_references() {
    let mut db = SpecctraDb::default();
    db.load_pcb("(pcb x (network (net N1 (pins U1-1 \"U 2\"-\"3\" R1-2))))\n").unwrap();
    let net = &db.pcb.as_ref().unwrap().network.as_ref().unwrap().nets[0];
    let pins: Vec<(&str, &str)> = net.pins.iter().map(|pin| (pin.component_id.as_str(), pin.pin_id.as_str())).collect();
    assert_eq!(pins, vec![("U1", "1"), ("U 2", "3"), ("R1", "2")]);
}

#[test]
fn rejects_a_broken_design() {
    let mut db = SpecctraDb::default();
    assert!(db.load_pcb("(pcb x (structure (bogus)))").is_err());
    assert!(db.load_pcb("(pcb x (unit mm)").is_err());
}
