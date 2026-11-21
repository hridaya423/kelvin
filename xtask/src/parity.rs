use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const BEGIN: &str = "<!-- weighted:begin -->\n";
const END: &str = "<!-- weighted:end -->";
const COLUMNS: &str = "Rows | Weight | Weighted done | Weighted done + half of partial | Unweighted done |\n| --- | ---: | ---: | ---: | ---: | ---: |\n";
const ORACLE_COLUMNS: &str = "Weighted done | Done with a KiCad oracle | Done without a KiCad oracle | `done` rows without | Their weight |\n| --- | ---: | ---: | ---: | ---: | ---: |\n";
const WITHOUT_ORACLE_NOTE: &str = "No KiCad oracle: ";
const EVIDENCE_CHARS: usize = 300;

#[derive(Default, Clone, Copy)]
struct Tally {
    rows: u32,
    done_rows: u32,
    weight: u32,
    done: u32,
    partial: u32,
    done_rows_without_oracle: u32,
    done_without_oracle: u32,
}

fn percent(part: f64, whole: u32) -> f64 {
    100.0 * part / f64::from(whole.max(1))
}

impl Tally {
    fn add(&mut self, weight: u32, status: &str, without_oracle: bool) {
        self.rows += 1;
        self.weight += weight;
        match status {
            "done" => {
                self.done_rows += 1;
                self.done += weight;
                if without_oracle {
                    self.done_rows_without_oracle += 1;
                    self.done_without_oracle += weight;
                }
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
            done_rows_without_oracle: self.done_rows_without_oracle + other.done_rows_without_oracle,
            done_without_oracle: self.done_without_oracle + other.done_without_oracle,
        }
    }

    fn row(self, label: &str) -> String {
        format!(
            "| {label} | {} | {} | {:.1} % | {:.1} % | {:.1} % |\n",
            self.rows,
            self.weight,
            percent(f64::from(self.done), self.weight),
            percent(f64::from(self.done) + f64::from(self.partial) / 2.0, self.weight),
            percent(f64::from(self.done_rows), self.rows),
        )
    }

    fn oracle_row(self, label: &str) -> String {
        format!(
            "| {label} | {:.1} % | {:.1} % | {:.1} % | {} | {} |\n",
            percent(f64::from(self.done), self.weight),
            percent(f64::from(self.done - self.done_without_oracle), self.weight),
            percent(f64::from(self.done_without_oracle), self.weight),
            self.done_rows_without_oracle,
            self.done_without_oracle,
        )
    }
}

struct DoneWithoutOracle {
    weight: u32,
    table_row: String,
}

struct Area {
    title: String,
    engine: Tally,
    app: Tally,
    done_without_oracle: Vec<DoneWithoutOracle>,
}

fn evidence(note: &str) -> String {
    let note = note.strip_prefix(WITHOUT_ORACLE_NOTE).unwrap_or(note);
    if note.chars().count() <= EVIDENCE_CHARS {
        return note.to_string();
    }
    let mut start: String = note.chars().take(EVIDENCE_CHARS).collect();
    if start.matches('`').count() % 2 == 1 {
        start.push('`');
    }
    start + " ..."
}

fn area(text: &str, file: &str) -> Result<Area, String> {
    let title = text.lines().next().unwrap_or_default().trim_start_matches("# ").to_string();
    let mut area = Area { title, engine: Tally::default(), app: Tally::default(), done_without_oracle: Vec::new() };
    let rows = text.lines().skip_while(|line| !line.starts_with("| Feature |")).skip(2).take_while(|line| line.starts_with("| "));
    for line in rows {
        let unescaped = line.replace("\\|", "\u{0}");
        let cells: Vec<&str> = unescaped.split('|').map(str::trim).collect();
        let [_, feature, _, stream, size, surface, oracle, status, note, _] = cells.as_slice() else {
            return Err(format!("{file}: a row does not have 8 cells: {line}"));
        };
        let weight = match *size {
            "S" => 1,
            "M" => 3,
            "L" => 8,
            "XL" => 20,
            other => return Err(format!("{file}: size `{other}` in: {line}")),
        };
        let without_oracle = oracle.starts_with("none") || note.starts_with(WITHOUT_ORACLE_NOTE);
        match *surface {
            "engine" => area.engine.add(weight, status, without_oracle),
            "app" => area.app.add(weight, status, without_oracle),
            other => return Err(format!("{file}: surface `{other}` in: {line}")),
        }
        if *status == "done" && without_oracle {
            let table_row = format!("| {feature} | {size} | {stream} | {} | {oracle} | {} |\n", area.title, evidence(note)).replace('\u{0}', "\\|");
            area.done_without_oracle.push(DoneWithoutOracle { weight, table_row });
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
    write!(text, "\nA `done` row is without a KiCad oracle when its oracle column starts with `none` or its note starts with `{WITHOUT_ORACLE_NOTE}`; `cargo xtask parity-without-oracle` prints those rows.\n\n| Surface | {ORACLE_COLUMNS}").expect("a string accepts writes");
    text += &engine.oracle_row("engine");
    text += &app.oracle_row("app");
    text += &engine.plus(app).oracle_row("**both**");
    write!(text, "\n| Area | {COLUMNS}").expect("a string accepts writes");
    for area in areas {
        text += &area.engine.plus(area.app).row(&area.title);
    }
    text
}

fn docs() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs")
}

fn areas() -> Result<Vec<Area>, String> {
    let mut files: Vec<PathBuf> = fs::read_dir(docs().join("parity")).expect("docs/parity exists").flatten().map(|entry| entry.path()).collect();
    files.sort();
    files
        .iter()
        .filter(|path| !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("14")))
        .map(|path| area(&fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?, &path.display().to_string()))
        .collect()
}

pub fn report(date: &str) -> ExitCode {
    let areas = match areas() {
        Ok(areas) => areas,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let block = block(date, &areas);
    let ledger = docs().join("parity.md");
    let text = fs::read_to_string(&ledger).expect("docs/parity.md exists");
    let (Some(begin), Some(end)) = (text.find(BEGIN), text.find(END)) else {
        eprintln!("docs/parity.md does not have the markers {} and {END}", BEGIN.trim_end());
        return ExitCode::FAILURE;
    };
    fs::write(&ledger, format!("{}{block}{}", &text[..begin + BEGIN.len()], &text[end..])).expect("docs/parity.md is writable");
    print!("{block}");
    ExitCode::SUCCESS
}

pub fn without_oracle() -> ExitCode {
    let areas = match areas() {
        Ok(areas) => areas,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let mut rows: Vec<&DoneWithoutOracle> = areas.iter().flat_map(|area| &area.done_without_oracle).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.weight));
    let weight: u32 = rows.iter().map(|row| row.weight).sum();
    println!("{} `done` rows without a KiCad oracle, weight {weight}; the evidence is the start of the row's note.\n", rows.len());
    println!("| Row | Size | Stream | Area | Oracle column | Evidence |\n| --- | --- | --- | --- | --- | --- |");
    for row in rows {
        print!("{}", row.table_row);
    }
    ExitCode::SUCCESS
}
