use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const BEGIN: &str = "<!-- weighted:begin -->\n";
const END: &str = "<!-- weighted:end -->";
const COLUMNS: &str = "Rows | Weight | Weighted done | Weighted done + half of partial | Unweighted done |\n| --- | ---: | ---: | ---: | ---: | ---: |\n";

#[derive(Default, Clone, Copy)]
struct Tally {
    rows: u32,
    done_rows: u32,
    weight: u32,
    done: u32,
    partial: u32,
}

impl Tally {
    fn add(&mut self, weight: u32, status: &str) {
        self.rows += 1;
        self.weight += weight;
        match status {
            "done" => {
                self.done_rows += 1;
                self.done += weight;
            }
            "partial" => self.partial += weight,
            _ => {}
        }
    }

    fn plus(self, other: Tally) -> Tally {
        Tally {
            rows: self.rows + other.rows,
            done_rows: self.done_rows + other.done_rows,
            weight: self.weight + other.weight,
            done: self.done + other.done,
            partial: self.partial + other.partial,
        }
    }

    fn row(self, label: &str) -> String {
        let percent = |part: f64, whole: u32| 100.0 * part / f64::from(whole.max(1));
        format!(
            "| {label} | {} | {} | {:.1} % | {:.1} % | {:.1} % |\n",
            self.rows,
            self.weight,
            percent(f64::from(self.done), self.weight),
            percent(f64::from(self.done) + f64::from(self.partial) / 2.0, self.weight),
            percent(f64::from(self.done_rows), self.rows),
        )
    }
}

struct Area {
    title: String,
    engine: Tally,
    app: Tally,
}

fn area(text: &str, file: &str) -> Result<Area, String> {
    let mut area = Area { title: text.lines().next().unwrap_or_default().trim_start_matches("# ").to_string(), engine: Tally::default(), app: Tally::default() };
    let rows = text.lines().skip_while(|line| !line.starts_with("| Feature |")).skip(2).take_while(|line| line.starts_with("| "));
    for line in rows {
        let unescaped = line.replace("\\|", "\u{0}");
        let cells: Vec<&str> = unescaped.split('|').map(str::trim).collect();
        let [_, _, _, _, size, surface, _, status, _, _] = cells.as_slice() else {
            return Err(format!("{file}: a row does not have 8 cells: {line}"));
        };
        let weight = match *size {
            "S" => 1,
            "M" => 3,
            "L" => 8,
            "XL" => 20,
            other => return Err(format!("{file}: size `{other}` in: {line}")),
        };
        match *surface {
            "engine" => area.engine.add(weight, status),
            "app" => area.app.add(weight, status),
            other => return Err(format!("{file}: surface `{other}` in: {line}")),
        }
    }
    Ok(area)
}

fn block(date: &str, areas: &[Area]) -> String {
    let total = |pick: fn(&Area) -> Tally| areas.iter().map(pick).fold(Tally::default(), Tally::plus);
    let (engine, app) = (total(|area| area.engine), total(|area| area.app));
    let mut text = format!("State of the row files on {date}, computed by `cargo xtask parity {date}`.\n\n| Surface | {COLUMNS}");
    text += &engine.row("engine");
    text += &app.row("app");
    text += &engine.plus(app).row("**both**");
    write!(text, "\n| Area | {COLUMNS}").expect("a string accepts writes");
    for area in areas {
        text += &area.engine.plus(area.app).row(&area.title);
    }
    text
}

pub fn report(date: &str) -> ExitCode {
    let docs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs");
    let mut files: Vec<PathBuf> = fs::read_dir(docs.join("parity")).expect("docs/parity exists").flatten().map(|entry| entry.path()).collect();
    files.sort();
    let areas: Result<Vec<Area>, String> = files
        .iter()
        .filter(|path| !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("14")))
        .map(|path| area(&fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?, &path.display().to_string()))
        .collect();
    let areas = match areas {
        Ok(areas) => areas,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let block = block(date, &areas);
    let ledger = docs.join("parity.md");
    let text = fs::read_to_string(&ledger).expect("docs/parity.md exists");
    let (Some(begin), Some(end)) = (text.find(BEGIN), text.find(END)) else {
        eprintln!("docs/parity.md does not have the markers {} and {END}", BEGIN.trim_end());
        return ExitCode::FAILURE;
    };
    fs::write(&ledger, format!("{}{block}{}", &text[..begin + BEGIN.len()], &text[end..])).expect("docs/parity.md is writable");
    print!("{block}");
    ExitCode::SUCCESS
}
