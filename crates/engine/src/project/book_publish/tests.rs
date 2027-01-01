use std::fs;

use super::*;

fn labels() -> Labels {
    Labels { home: "Home".to_owned(), unlisted: "Not in the index".to_owned(), contents: "Contents".to_owned(), documentation: "Documentation".to_owned(), alerts: ["Note", "Tip", "Important", "Warning", "Caution"].map(str::to_owned) }
}

const FACES: Faces = Faces {
    text: include_bytes!("../../../../app/assets/fonts/Inter-Regular.ttf"),
    strong: include_bytes!("../../../../app/assets/fonts/Inter-SemiBold.ttf"),
    mono: include_bytes!("../../../../app/assets/fonts/IBMPlexMono-Regular.ttf"),
};

#[test]
fn a_published_book_keeps_its_words_and_links_and_never_covers_other_files() {
    let dir = std::env::temp_dir().join(format!("kelvin-book-publish-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("Doc/power")).unwrap();
    fs::write(dir.join("README.md"), "# Repository\n").unwrap();
    fs::write(dir.join("Doc/README.md"), "# Main board\n\nSee [5 V](power/regulator.md#noise), [U3](../board.kicad_pcb#U3), [gone](gone.md) and [front](../README.md).\n").unwrap();
    fs::write(dir.join("Doc/SUMMARY.md"), "# Summary\n\n[Start](README.md)\n\n- [Power](power.md)\n    - [5 V](power/regulator.md)\n").unwrap();
    fs::write(dir.join("Doc/power.md"), "# Power\n\n```mermaid\ngraph LR\nA --> B\n```\n\n```mermaid\n<nothing>\n```\n").unwrap();
    fs::write(dir.join("Doc/power/regulator.md"), "# 5 V\n\n## Noise\n\nBack [home](../README.md).\n").unwrap();

    let draw = |source: &str| source.contains("-->").then(|| Diagram { png: b"drawn".to_vec(), width: 120 });
    let labels = labels();
    let print = Print { labels: &labels, draw: &draw, faces: FACES, details: &[("Revision".to_owned(), "B".to_owned())], accent: Accent([255, 212, 0]) };
    let site = dir.join("site");
    let shelf = || Shelf::read(&dir, "Board", "Home").unwrap();
    let whole = |format: Format| {
        let shelf = shelf();
        shelf.volumes(&vec![true; shelf.sections.len()], Split::Together, format).remove(0)
    };
    let publish = |to: &Path| super::publish(&dir, &whole(Format::Html), &print, Format::Html, to);
    assert_eq!(publish(&site).unwrap().pages, 3);
    let home = fs::read_to_string(site.join("index.html")).unwrap();
    assert!(home.contains("<a href=\"Doc/power/regulator.html#noise\">5 V</a>, <code>U3</code>, gone and front"), "{home}");
    assert_eq!((home.matches("href=\"index.html\">Start<").count(), home.contains(">Home<")), (1, false), "the index names the home page once: {home}");
    assert!(fs::read_to_string(site.join("Doc/power/regulator.html")).unwrap().contains("Back <a href=\"../../index.html\">home</a>"));
    assert!(home.contains(">Main board</a></h1>"), "the first page names the book: {home}");
    let power = fs::read_to_string(site.join("Doc/power.html")).unwrap();
    assert!(power.contains("<img src=\"../kelvin-diagrams/1.png\" width=\"120\" alt=\"graph LR\nA --&gt; B\">") && power.contains("<code class=\"language-mermaid\">&lt;nothing&gt;"), "{power}");
    assert_eq!(fs::read(site.join("kelvin-diagrams/1.png")).unwrap(), b"drawn");
    assert!(publish(&site).is_ok(), "a site that Kelvin made is written again");

    fs::write(dir.join("Doc/SUMMARY.md"), "# Summary\n\n[Start](README.md)\n\n- [Tests](tests.md)\n- [Power/A](power.md)\n    - [5 V](power/regulator.md)\n").unwrap();
    fs::write(dir.join("Doc/tests.md"), "# Tests\n\nSee [power](power.md).\n").unwrap();
    let parts = shelf();
    assert_eq!(parts.sections.iter().map(|section| (section.title.as_str(), section.pages)).collect::<Vec<_>>(), [("Start", 1), ("Tests", 1), ("Power/A", 2)]);
    let apart = parts.volumes(&[false, true, true], Split::Apart, Format::Pdf);
    assert_eq!(apart.iter().map(|volume| volume.file_name(Format::Pdf)).collect::<Vec<_>>(), ["Board - Tests.pdf", "Board - Power-A.pdf"]);
    assert_eq!(parts.left_out(&apart), [("Tests", "Power/A"), ("5 V", "Start")].map(|(from, to)| (from.to_owned(), to.to_owned())));
    assert_eq!(super::publish(&dir, &apart[1], &print, Format::Html, &site).unwrap().pages, 2);
    let front = fs::read_to_string(site.join("index.html")).unwrap();
    assert!(front.contains("href=\"index.html\">Power/A<") && front.contains("href=\"Doc/power/regulator.html\">5 V<") && !front.contains("Tests"), "{front}");
    assert!(fs::read_to_string(site.join("Doc/power/regulator.html")).unwrap().contains("Back home"), "a link to a page that is left out is text");
    assert!(!site.join("Doc/power.html").exists(), "no page of the whole book stays in the site of a part");
    let file = dir.join("part.pdf");
    super::publish(&dir, &apart[1], &print, Format::Pdf, &file).unwrap();
    let read = pdf_extract::extract_text_from_mem(&fs::read(&file).unwrap()).unwrap();
    assert!(read.contains("Power/A") && read.contains("Main board") && !read.contains("Tests") && !read.contains("Documentation"), "{read}");
    fs::remove_file(dir.join("Doc/tests.md")).unwrap();
    fs::write(dir.join("Doc/SUMMARY.md"), "# Summary\n\n[Start](README.md)\n\n- [Power](power.md)\n    - [5 V](power/regulator.md)\n").unwrap();

    let css = fs::read_to_string(site.join("style.css")).unwrap();
    assert!(css.contains("--accent: #8A7200;") && css.contains("--accent: #FFD400;"), "yellow is darker on white and stays on black: {}", &css[..140]);
    fs::create_dir_all(dir.join(".kelvin")).unwrap();
    fs::write(dir.join(".kelvin/docs.json"), "{\"other\": 1}").unwrap();
    Accent([46, 125, 79]).remember(&dir).unwrap();
    assert_eq!(Accent::remembered(&dir).unwrap(), Accent([46, 125, 79]));
    assert!(fs::read_to_string(dir.join(".kelvin/docs.json")).unwrap().contains("\"other\": 1"), "a setting that Kelvin does not know stays");

    let other = dir.join("other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("index.html"), "mine").unwrap();
    assert_eq!(site_folder(&other, "board-docs").unwrap(), other.join("board-docs"));
    assert_eq!(site_folder(&site, "board-docs").unwrap(), site);
    assert!(matches!(publish(&other), Err(PublishError::NotOurs(_))));
    assert_eq!(fs::read_to_string(other.join("index.html")).unwrap(), "mine");
    assert!(matches!(publish(&dir), Err(PublishError::IntoTheBook(_))) && matches!(publish(&dir.join("Doc/power")), Err(PublishError::IntoTheBook(_))));

    let rows: String = (0..90).map(|row| format!("| R{row} | {row} k |\n")).collect();
    fs::write(dir.join("Doc/power.md"), format!("# Power\n\nThe **5 V** rail, *see* [Noise](power/regulator.md#noise) and \u{96fb}\u{6e90}.\n\n- one **two**\n- [x] three\n    - four\n\n1. five\n\n> [!WARNING]\n> six\n\n| Part | Value |\n| --- | ---: |\n{rows}")).unwrap();
    let file = dir.join("book.pdf");
    let made = super::publish(&dir, &whole(Format::Pdf), &print, Format::Pdf, &file).unwrap();
    let bytes = fs::read(&file).unwrap();
    let read = pdf_extract::extract_text_from_mem(&bytes).unwrap();
    let told = read.split_whitespace().collect::<Vec<_>>().join(" ");
    for words in ["Documentation", "Revision B", "Contents", "The 5 V rail, see Noise and", "one two", "three", "four", "1. five", "Warning six", "R89 89 k"] {
        assert!(told.contains(words), "{words:?} is not in the PDF: {told}");
    }
    assert!(told.matches("Part Value").count() > 1, "a long table repeats its head on each page: {told}");
    assert!(made.pages >= 6 && bytes.len() < 200_000, "only the used letters are in the file: {} pages, {} bytes", made.pages, bytes.len());
    let _ = fs::remove_dir_all(&dir);
}
