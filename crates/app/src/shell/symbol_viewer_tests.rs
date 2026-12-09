use super::{State, View};

fn property(name: &str, value: &str, hidden: bool) -> String {
    format!("(property \"{name}\" \"{value}\" (at 0 0 0) (effects (font (size 1.27 1.27)){}))\n", if hidden { " hide" } else { "" })
}

fn pin(number: usize, unit: usize, body_style: usize) -> (String, String) {
    let part = format!("(pin passive line (at -5.08 {} 0) (length 2.54) (name \"P{number}\" (effects (font (size 1.27 1.27)))) (number \"{number}\" (effects (font (size 1.27 1.27)))))\n", number as f64 * 2.54);
    (format!("(symbol \"S_{unit}_{body_style}\" (rectangle (start -2.54 7.62) (end 2.54 -2.54) (stroke (width 0.254) (type default)) (fill (type background)))\n{part})\n"), part)
}

fn symbol(name: &str, tags: &str, description: &str, units: usize, demorgan: bool) -> String {
    let mut parts = String::new();
    for unit in 1..=units {
        for body_style in 1..=if demorgan { 2 } else { 1 } {
            parts.push_str(&pin(unit, unit, body_style).0.replace("S_", &format!("{name}_")));
        }
    }
    let fields = [property("Reference", "U", false), property("Value", name, false), property("Footprint", "", true), property("Datasheet", "", true), property("Description", description, true), property("ki_keywords", tags, true)].concat();
    let style = if demorgan { "(body_styles demorgan)\n" } else { "" };
    format!("(symbol \"{name}\" {style}(in_bom yes) (on_board yes)\n{fields}{parts})\n")
}

fn viewer_state(name: &str) -> (State, std::path::PathBuf) {
    let dir = crate::test_ref::scratch(&format!("symbol-viewer-{name}"));
    let mini = [symbol("Gate", "logic nand", "quad gate", 4, true), symbol("Amp2", "opamp", "dual amp", 2, false), symbol("Amp10", "opamp", "tenfold amp", 1, false), symbol("Amp9", "opamp", "ninefold amp", 1, false)].concat();
    let other = symbol("Plug", "socket", "a plug", 1, false);
    for (library, parts) in [("Mini", mini), ("Other", other)] {
        std::fs::write(dir.join(format!("{library}.kicad_sym")), format!("(kicad_symbol_lib (version 20241209) (generator \"kicad_symbol_editor\") (generator_version \"9.0\")\n{parts})\n")).unwrap();
    }
    std::fs::write(dir.join("p.kicad_pro"), "{ \"libraries\": { \"pinned_symbol_libs\": [\"Other\"] } }\n").unwrap();
    std::fs::write(
        dir.join("sym-lib-table"),
        "(sym_lib_table (version 7)\n(lib (name \"Mini\") (type \"KiCad\") (uri \"${KIPRJMOD}/Mini.kicad_sym\") (options \"\") (descr \"\"))\n(lib (name \"Other\") (type \"KiCad\") (uri \"${KIPRJMOD}/Other.kicad_sym\") (options \"\") (descr \"\")))\n",
    )
    .unwrap();
    std::fs::write(dir.join("p.kicad_sch"), "(kicad_sch (version 20250114) (generator \"eeschema\") (generator_version \"9.0\") (uuid \"11111111-1111-1111-1111-111111111111\") (paper \"A4\") (lib_symbols))\n").unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    (s, dir)
}

fn libraries(s: &State) -> Vec<(String, bool)> {
    s.symbol_viewer.as_ref().unwrap().libraries.iter().map(|entry| (entry.name.clone(), entry.pinned)).collect()
}

fn symbols(s: &State) -> Vec<String> {
    s.symbol_viewer.as_ref().unwrap().symbols.iter().map(|entry| entry.name.clone()).collect()
}

