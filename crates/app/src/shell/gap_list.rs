use std::io::Write;

pub fn stale(list: &str, gap: &str) {
    let Ok(path) = std::env::var("KELVIN_STALE_GAPS") else { return };
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("the file of stale gaps opens");
    writeln!(file, "{list}: {gap}").expect("the stale gap is written");
}

pub fn check(list: &str, recorded: &[&str], found: &[&str]) {
    let unrecorded: Vec<&&str> = found.iter().filter(|gap| !recorded.contains(gap)).collect();
    assert!(unrecorded.is_empty(), "{list}: the recorded list does not name these gaps (close them, or name them in the list and in the ledger row): {unrecorded:?}");
    for gap in recorded.iter().filter(|gap| !found.contains(gap)) {
        stale(list, gap);
    }
}
