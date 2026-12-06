mod mcp;
mod plugin_tools;
#[cfg(test)]
mod replay;
mod render;
mod session;

use std::io::Write;

#[cfg(feature = "mem-probe")]
#[global_allocator]
static ALLOCATOR: kelvin_engine::kprobe::Counting = kelvin_engine::kprobe::Counting;

#[cfg(not(feature = "mem-probe"))]
#[global_allocator]
static ALLOCATOR: kelvin_engine::bigalloc::Paged = kelvin_engine::bigalloc::Paged;

fn main() {
    #[cfg(feature = "mem-probe")]
    kelvin_engine::kprobe::start();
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
        std::process::exit(kelvin_ax::ax::shell::run(&argv[2..]));
    }
    if argv.get(1).is_some_and(|command| command == "api") {
        std::process::exit(kelvin_ax::cli::api::run(&argv[2..]));
    }
    let outcome = if argv.get(1).is_some_and(|command| command == "lib") {
        kelvin_ax::parts::run(&argv[2..])
    } else if argv.get(1).is_some_and(|command| command == "plugin") {
        kelvin_ax::plugin::run(&argv[2..])
    } else if kelvin_ax::cli::pcb_studio::wanted(&argv) {
        kelvin_ax::cli::pcb_studio::run(&argv)
    } else if argv.get(1).is_some_and(|command| command == "render") {
        kelvin_ax::preview::run(&argv[2..])
    } else if argv.get(1..4).is_some_and(|command| command == ["pcb", "export", "glb"]) && argv.iter().any(|flag| flag == "--studio") {
        kelvin_ax::studio::run_glb(&argv[4..])
    } else if argv.get(1..4).is_some_and(|command| command == ["pcb", "export", "pcb3d"]) {
        kelvin_ax::studio::run_pcb3d(&argv[4..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "plot") {
        kelvin_ax::plot::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "fab") {
        kelvin_ax::fab::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "ibom") {
        kelvin_ax::ibom::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "stitch") {
        kelvin_ax::stitch::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "models") {
        kelvin_ax::models::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "stackup") {
        kelvin_ax::stackup::run(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "place") {
        kelvin_ax::exporters::run_place(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "vrml") {
        kelvin_ax::exporters::run_vrml(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "jobfile") {
        kelvin_ax::exporters::run_jobfile(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "drill") {
        kelvin_ax::plot::run_drill(&argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "diff") {
        kelvin_ax::diff::run(kelvin_engine::vcs::diff::DocKind::Board, &argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "sch") && argv.get(2).is_some_and(|command| command == "diff") {
        kelvin_ax::diff::run(kelvin_engine::vcs::diff::DocKind::Schematic, &argv[3..])
    } else if argv.get(1).is_some_and(|command| command == "pcb") && argv.get(2).is_some_and(|command| command == "update") {
        kelvin_ax::update::run(&argv[3..])
    } else {
        kelvin_ax::cli::execute(&argv)
    };
    let _ = std::io::stdout().write_all(outcome.stdout.as_bytes());
    let _ = std::io::stderr().write_all(outcome.stderr.as_bytes());
    std::process::exit(outcome.code);
}
