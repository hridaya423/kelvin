mod mcp;
mod plugin_tools;
mod render;
mod session;

use std::io::Write;

fn main() {
    let argv: Vec<String> = std::env::args_os().map(|arg| arg.to_string_lossy().into_owned()).collect();
    if argv.get(1).is_some_and(|command| command == "mcp") {
        let words = &argv[2..];
        let full_tools = words.iter().any(|word| word == "--full-tools");
        if words.first().is_some_and(|flag| flag == "--attach") {
            if full_tools {
                eprintln!("--full-tools serves the old tool list over stdio only; an attached app serves the v2 tools");
                std::process::exit(2);
            }
            std::process::exit(session::attach(words.get(1).map(String::as_str)));
        }
        let project = words.iter().find(|word| *word != "--full-tools").map(String::as_str);
        std::process::exit(session::serve(project, full_tools));
    }
    if argv.get(1).is_some_and(|command| command == "ax") {
        std::process::exit(kelvin_cli::ax::shell::run(&argv[2..]));
    }
    if argv.get(1).is_some_and(|command| command == "api") {
        std::process::exit(kelvin_cli::cli::api::run(&argv[2..]));
    }
    let outcome = if argv.get(1).is_some_and(|command| command == "lib") {
        kelvin_cli::parts::run(&argv[2..])
    } else if argv.get(1).is_some_and(|command| command == "plugin") {
        kelvin_cli::plugin::run(&argv[2..])
    } else if kelvin_cli::cli::pcb_studio::wanted(&argv) {
        kelvin_cli::cli::pcb_studio::run(&argv)
    } else if argv.get(1).is_some_and(|command| command == "render") {
        kelvin_cli::preview::run(&argv[2..])
    } else if argv.get(1..4).is_some_and(|command| command == ["pcb", "export", "glb"]) && argv.iter().any(|flag| flag == "--studio") {
        kelvin_cli::studio::run_glb(&argv[4..])
    } else if argv.get(1..4).is_some_and(|command| command == ["pcb", "export", "pcb3d"]) {
        kelvin_cli::studio::run_pcb3d(&argv[4..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "plot") {
        kelvin_cli::plot::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "fab") {
        kelvin_cli::fab::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "ibom") {
        kelvin_cli::ibom::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "stitch") {
        kelvin_cli::stitch::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "models") {
        kelvin_cli::models::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "stackup") {
        kelvin_cli::stackup::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "place") {
        kelvin_cli::exporters::run_place(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "vrml") {
        kelvin_cli::exporters::run_vrml(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "jobfile") {
        kelvin_cli::exporters::run_jobfile(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "drill") {
        kelvin_cli::plot::run_drill(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "diff") {
        kelvin_cli::diff::run(kelvin_engine::vcs::diff::DocKind::Board, &argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "sch") && argv.get(2).is_some_and(|command| command == "diff") {
        kelvin_cli::diff::run(kelvin_engine::vcs::diff::DocKind::Schematic, &argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "update") {
        kelvin_cli::update::run(&argv[3..])
    } else {
        kelvin_cli::cli::execute(&argv)
    };
    let _ = std::io::stdout().write_all(outcome.stdout.as_bytes());
    let _ = std::io::stderr().write_all(outcome.stderr.as_bytes());
    std::process::exit(outcome.code);
}
