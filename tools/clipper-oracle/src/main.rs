mod corpus;
mod random;
mod wire;

use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
struct Tally {
    cases: u64,
    mismatches: u64,
    rust_ns: i64,
    cpp_ns: i64,
    words: u64,
}

struct Options {
    cases: u64,
    seed: u64,
    corpus: Option<PathBuf>,
    dump: PathBuf,
    replay: Option<PathBuf>,
    bench: Option<PathBuf>,
    runs: usize,
}

fn parse_args() -> Options {
    let mut o = Options {
        cases: 100_000,
        seed: 1,
        corpus: Some(PathBuf::from("D:/kelvin/ref/kicad/demos")),
        dump: PathBuf::from("D:/kelvin/tmp/clipper-mismatch"),
        replay: None,
        bench: None,
        runs: 3,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--cases" => o.cases = args.next().unwrap().parse().unwrap(),
            "--seed" => o.seed = args.next().unwrap().parse().unwrap(),
            "--corpus" => o.corpus = Some(PathBuf::from(args.next().unwrap())),
            "--no-corpus" => o.corpus = None,
            "--dump" => o.dump = PathBuf::from(args.next().unwrap()),
            "--replay" => o.replay = Some(PathBuf::from(args.next().unwrap())),
            "--bench" => o.bench = Some(PathBuf::from(args.next().unwrap())),
            "--runs" => o.runs = args.next().unwrap().parse().unwrap(),
            other => panic!("unknown argument {other}"),
        }
    }
    o
}

fn to_bytes(words: &[i64]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn from_bytes(bytes: &[u8]) -> Vec<i64> {
    bytes.chunks_exact(8).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect()
}

fn first_difference(a: &[i64], b: &[i64]) -> usize {
    a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()))
}

fn check(input: &[i64]) -> (bool, i64, i64, usize, Option<String>) {
    let cpp = wire::run_cpp(input);
    let rust = std::panic::catch_unwind(|| wire::run_rust(input));
    match rust {
        Ok(rust) => {
            let equal = rust.words == cpp.words;
            let detail = (!equal).then(|| {
                let i = first_difference(&rust.words, &cpp.words);
                format!("rust {} words, cpp {} words, first difference at word {i}", rust.words.len(), cpp.words.len())
            });
            (equal, rust.ns, cpp.ns, cpp.words.len(), detail)
        }
        Err(_) => (false, 0, cpp.ns, cpp.words.len(), Some("rust panicked".to_string())),
    }
}

fn bench(dir: &std::path::Path, runs: usize) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    println!("{:<48} {:>10} {:>10} {:>10} {:>6} {:>6}", "call", "in words", "c++ ms", "rust ms", "ratio", "equal");
    let (mut cpp_total, mut rust_total, mut unequal) = (0.0, 0.0, 0);
    for file in files {
        let input = from_bytes(&std::fs::read(&file).unwrap());
        let mut cpp_ms = f64::MAX;
        let mut rust_ms = f64::MAX;
        let mut equal = true;
        for _ in 0..runs {
            let cpp = wire::run_cpp(&input);
            let rust = wire::run_rust(&input);
            equal &= cpp.words == rust.words;
            cpp_ms = cpp_ms.min(cpp.ns as f64 / 1e6);
            rust_ms = rust_ms.min(rust.ns as f64 / 1e6);
        }
        unequal += !equal as usize;
        cpp_total += cpp_ms;
        rust_total += rust_ms;
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        println!("{name:<48} {:>10} {cpp_ms:>10.1} {rust_ms:>10.1} {:>6.2} {equal:>6}", input.len(), rust_ms / cpp_ms);
    }
    println!("{:<48} {:>10} {cpp_total:>10.1} {rust_total:>10.1} {:>6.2} {:>6}", "total", "", rust_total / cpp_total, unequal == 0);
    if unequal > 0 {
        std::process::exit(1);
    }
}

fn main() {
    let o = parse_args();

    if let Some(dir) = &o.bench {
        bench(dir, o.runs);
        return;
    }

    if let Some(file) = &o.replay {
        let input = from_bytes(&std::fs::read(file).unwrap());
        let cpp = wire::run_cpp(&input);
        let rust = wire::run_rust(&input);
        println!("cpp  {:?}", cpp.words);
        println!("rust {:?}", rust.words);
        println!("equal: {}", cpp.words == rust.words);
        return;
    }

    std::panic::set_hook(Box::new(|info| eprintln!("panic: {info}")));
    std::fs::create_dir_all(&o.dump).unwrap();

    let mut tallies: BTreeMap<&'static str, Tally> = BTreeMap::new();
    let mut dumped = 0;
    let mut record = |kind: &'static str, input: &[i64], index: u64, tallies: &mut BTreeMap<&'static str, Tally>| {
        let (equal, rust_ns, cpp_ns, words, detail) = check(input);
        let t = tallies.entry(kind).or_default();
        t.cases += 1;
        t.rust_ns += rust_ns;
        t.cpp_ns += cpp_ns;
        t.words += words as u64;
        if !equal {
            t.mismatches += 1;
            if dumped < 50 {
                dumped += 1;
                let file = o.dump.join(format!("{kind}-{index}.bin"));
                std::fs::write(&file, to_bytes(input)).unwrap();
                println!("MISMATCH {kind} #{index}: {} -> {}", detail.unwrap_or_default(), file.display());
            }
        }
    };

    let mut rng = random::Rng::new(o.seed);
    for i in 0..o.cases {
        let (kind, input) = random::random_case(&mut rng);
        record(kind, &input, i, &mut tallies);
    }

    if let Some(dir) = &o.corpus {
        let boards = corpus::load_boards(dir);
        let zones: usize = boards.iter().map(|b| b.1.len()).sum();
        let filled: usize = boards.iter().flat_map(|b| &b.1).map(|z| z.filled.len()).sum();
        println!("corpus: {} boards, {zones} zones, {filled} filled polygons", boards.len());
        for (i, (kind, input)) in corpus::cases(&boards).into_iter().enumerate() {
            record(kind, &input, i as u64, &mut tallies);
        }
    }

    println!();
    println!("{:<16} {:>9} {:>11} {:>12} {:>12} {:>12} {:>8}", "kind", "cases", "mismatches", "out words", "rust ms", "c++ ms", "c++/rust");
    let mut total = Tally::default();
    for (kind, t) in &tallies {
        println!(
            "{:<16} {:>9} {:>11} {:>12} {:>12.1} {:>12.1} {:>8.2}",
            kind,
            t.cases,
            t.mismatches,
            t.words,
            t.rust_ns as f64 / 1e6,
            t.cpp_ns as f64 / 1e6,
            t.cpp_ns as f64 / t.rust_ns.max(1) as f64
        );
        total.cases += t.cases;
        total.mismatches += t.mismatches;
        total.rust_ns += t.rust_ns;
        total.cpp_ns += t.cpp_ns;
        total.words += t.words;
    }
    println!(
        "{:<16} {:>9} {:>11} {:>12} {:>12.1} {:>12.1} {:>8.2}",
        "total",
        total.cases,
        total.mismatches,
        total.words,
        total.rust_ns as f64 / 1e6,
        total.cpp_ns as f64 / 1e6,
        total.cpp_ns as f64 / total.rust_ns.max(1) as f64
    );
    if total.mismatches > 0 {
        std::process::exit(1);
    }
}
