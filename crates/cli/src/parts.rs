use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use kelvin_engine::parts::import::ImportOptions;
use kelvin_engine::parts::{Fetcher, ImportReport, PartData, PartError, PartLibrary, PartNumber, import_part, search};

use crate::cli::Outcome;
use crate::cli::common::{ERR_ARGS, ERR_INVALID_INPUT_FILE, ERR_UNKNOWN};

const USAGE: &str = "usage: kelvin lib import <C-number>... [--project DIR] [--replace] [--refresh] [--json]
       kelvin lib search <part number or keywords> [--limit N] [--refresh] [--json]";

struct Args {
    words: Vec<String>,
    project: PathBuf,
    limit: usize,
    replace: bool,
    refresh: bool,
    json: bool,
}

fn failure(code: i32, message: String) -> Outcome {
    Outcome { code, stderr: format!("{message}\n"), ..Outcome::default() }
}

fn exit_code(error: &PartError) -> i32 {
    match error {
        PartError::BadNumber(_) => ERR_ARGS,
        PartError::NoProject(_) | PartError::Library { .. } | PartError::Spec(_) => ERR_INVALID_INPUT_FILE,
        _ => ERR_UNKNOWN,
    }
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args { words: Vec::new(), project: PathBuf::from("."), limit: 10, replace: false, refresh: false, json: false };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--project" => parsed.project = PathBuf::from(value()?),
            "--limit" => parsed.limit = value()?.parse().map_err(|_| "--limit needs a number".to_string())?,
            "--replace" => parsed.replace = true,
            "--refresh" => parsed.refresh = true,
            "--json" => parsed.json = true,
            flag if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
            word => parsed.words.push(word.to_string()),
        }
    }
    Ok(parsed)
}

pub fn run(args: &[String]) -> Outcome {
    let Some((command, rest)) = args.split_first() else { return failure(ERR_ARGS, USAGE.to_string()) };
    let parsed = match parse(rest) {
        Ok(parsed) => parsed,
        Err(message) => return failure(ERR_ARGS, format!("{message}\n{USAGE}")),
    };
    let mut fetcher = Fetcher::for_user();
    fetcher.refresh = parsed.refresh;
    match command.as_str() {
        "import" => run_import(&fetcher, &parsed),
        "search" => run_search(&fetcher, &parsed),
        "--help" | "-h" => Outcome { stdout: format!("{USAGE}\n"), ..Outcome::default() },
        other => failure(ERR_ARGS, format!("unknown lib command {other}\n{USAGE}")),
    }
}

fn run_import(fetcher: &Fetcher, args: &Args) -> Outcome {
    if args.words.is_empty() {
        return failure(ERR_ARGS, format!("name at least one part number\n{USAGE}"));
    }
    let numbers: Result<Vec<PartNumber>, PartError> = args.words.iter().map(|word| PartNumber::parse(word)).collect();
    let numbers = match numbers {
        Ok(numbers) => numbers,
        Err(error) => return failure(exit_code(&error), error.to_string()),
    };
    let library = match PartLibrary::open(&args.project) {
        Ok(library) => library,
        Err(error) => return failure(exit_code(&error), error.to_string()),
    };
    let mut outcome = Outcome::default();
    let mut reports = Vec::new();
    for number in &numbers {
        match import_part(fetcher, &library, number, ImportOptions { replace: args.replace }) {
            Ok(report) => {
                if !args.json {
                    outcome.stdout.push_str(&describe(&report, &library.project_dir));
                }
                reports.push(report);
            }
            Err(error) => {
                outcome.code = exit_code(&error);
                outcome.stderr.push_str(&format!("{number}: {error}\n"));
            }
        }
    }
    if args.json {
        outcome.stdout = serde_json::to_string_pretty(&reports).expect("a report is plain data") + "\n";
    }
    outcome
}

fn stock_line(data: &PartData, old: bool) -> String {
    let price = data.unit_price().map(|price| format!(", ${price}")).unwrap_or_default();
    let class = if data.basic { "basic part" } else { "extended part" };
    let age = if old { ", from an old cache entry" } else { "" };
    format!("{} in stock{price}, {class}{age}", data.stock)
}

fn describe(report: &ImportReport, project: &Path) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "{} {} ({}), {}", report.number, report.mpn, report.manufacturer, report.package);
    let kept = if report.already_present { " (already in the library)" } else { "" };
    let _ = writeln!(text, "  symbol     {}{kept}", report.symbol_id);
    let _ = writeln!(text, "  footprint  {}", report.footprint_id);
    let _ = writeln!(text, "  3D model   {}", report.model.as_deref().unwrap_or("none"));
    if let Some(data) = &report.data {
        let _ = writeln!(text, "  stock      {}", stock_line(data, report.data_is_old));
    }
    if !report.datasheet.is_empty() {
        let _ = writeln!(text, "  datasheet  {}", report.datasheet);
    }
    let checks = &report.verification;
    let units = if report.units > 1 { format!(", {} units", report.units) } else { String::new() };
    let _ = writeln!(text, "  {} pins{units}, {} numbered pads", checks.pins, checks.pads);
    for (label, list) in [("pins without a pad", &checks.pins_without_pad), ("pads without a pin", &checks.pads_without_pin)] {
        if !list.is_empty() {
            let _ = writeln!(text, "  {label}: {}", list.join(", "));
        }
    }
    let _ = writeln!(text, "  symbol checker: {} messages; footprint checker: {} messages", checks.symbol_messages.len(), checks.footprint_messages.len());
    for message in checks.symbol_messages.iter().chain(&checks.footprint_messages).take(12) {
        let _ = writeln!(text, "    {message}");
    }
    for note in &report.notes {
        let _ = writeln!(text, "  note: {note}");
    }
    for path in &report.written {
        let shown = path.strip_prefix(project).unwrap_or(path);
        let _ = writeln!(text, "  wrote {}", shown.display());
    }
    text
}

fn run_search(fetcher: &Fetcher, args: &Args) -> Outcome {
    let query = args.words.join(" ");
    if query.is_empty() {
        return failure(ERR_ARGS, format!("name what to search for\n{USAGE}"));
    }
    let result = match search(fetcher, &query, args.limit) {
        Ok(result) => result,
        Err(error) => return failure(exit_code(&error), error.to_string()),
    };
    if args.json {
        return Outcome { stdout: serde_json::to_string_pretty(&result).expect("a result is plain data") + "\n", ..Outcome::default() };
    }
    let mut text = String::new();
    if result.parts.is_empty() {
        let _ = writeln!(text, "0 parts match {query:?}");
    } else {
        let old = if result.stale { " (from an old cache entry)" } else { "" };
        let _ = writeln!(text, "showing {} of {} parts for {query:?}{old}", result.parts.len(), result.total);
        for part in &result.parts {
            let price = part.unit_price().map(|price| format!("${price}")).unwrap_or_else(|| "no price".to_string());
            let class = if part.basic { "basic" } else { "extended" };
            let _ = writeln!(text, "{:<10} {:<28} {:<16} {:>9} in stock  {price:<9} {class:<8} {}", part.number, part.mpn, part.package, part.stock, part.manufacturer);
        }
        let _ = writeln!(text, "next: kelvin lib import {}", result.parts[0].number);
    }
    Outcome { stdout: text, ..Outcome::default() }
}
