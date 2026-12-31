use std::fs;

use super::pdf::{self, Block};
use super::*;

fn labels() -> Labels {
    Labels { home: "Home".to_owned(), unlisted: "Not in the index".to_owned(), contents: "Contents".to_owned(), alerts: ["Note", "Tip", "Important", "Warning", "Caution"].map(str::to_owned) }
}

fn words(blocks: &[Block]) -> String {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph { runs } => runs.iter().map(|run| run.text.as_str()).collect(),
            Block::List { items, .. } => items.iter().map(|item| words(item)).collect::<Vec<_>>().join("|"),
            Block::Quote { blocks } => words(blocks),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[test]
fn a_published_book_keeps_its_words_and_links_and_never_covers_other_files() {
    let dir = std::env::temp_dir().join(format!("kelvin-book-publish-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("Doc/power")).unwrap();
    fs::write(dir.join("README.md"), "# Repository\n").unwrap();
    fs::write(dir.join("Doc/README.md"), "# Board\n\nSee [5 V](power/regulator.md#noise), [U3](../board.kicad_pcb#U3), [gone](gone.md) and [front](../README.md).\n").unwrap();
    fs::write(dir.join("Doc/SUMMARY.md"), "# Summary\n\n[Start](README.md)\n\n- [Power](power.md)\n    - [5 V](power/regulator.md)\n").unwrap();
    fs::write(dir.join("Doc/power.md"), "# Power\n\n```mermaid\ngraph LR\nA --> B\n```\n\n```mermaid\n<nothing>\n```\n").unwrap();
    fs::write(dir.join("Doc/power/regulator.md"), "# 5 V\n\n## Noise\n\nBack [home](../README.md).\n").unwrap();

    let draw = |source: &str| source.contains("-->").then(|| Diagram { png: b"drawn".to_vec(), width: 120 });
    let site = dir.join("site");
    let publish = |to: &Path| super::publish(&dir, "Board", &labels(), &draw, Format::Html, to);
    assert_eq!(publish(&site).unwrap().pages, 3);
    let home = fs::read_to_string(site.join("index.html")).unwrap();
    assert!(home.contains("<a href=\"Doc/power/regulator.html#noise\">5 V</a>, <code>U3</code>, <code>gone</code> and <code>front</code>"), "{home}");
    assert_eq!((home.matches("href=\"index.html\">Start<").count(), home.contains(">Home<")), (1, false), "the index names the home page once: {home}");
    assert!(fs::read_to_string(site.join("Doc/power/regulator.html")).unwrap().contains("Back <a href=\"../../index.html\">home</a>"));
    let power = fs::read_to_string(site.join("Doc/power.html")).unwrap();
    assert!(power.contains("<img src=\"../kelvin-diagrams/1.png\" width=\"120\" alt=\"graph LR\nA --&gt; B\">") && power.contains("<code class=\"language-mermaid\">&lt;nothing&gt;"), "{power}");
    assert_eq!(fs::read(site.join("kelvin-diagrams/1.png")).unwrap(), b"drawn");
    assert!(publish(&site).is_ok(), "a site that Kelvin made is written again");

    let other = dir.join("other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("index.html"), "mine").unwrap();
    assert_eq!(site_folder(&other, "board-docs").unwrap(), other.join("board-docs"));
    assert_eq!(site_folder(&site, "board-docs").unwrap(), site);
    assert!(matches!(publish(&other), Err(PublishError::NotOurs(_))));
    assert_eq!(fs::read_to_string(other.join("index.html")).unwrap(), "mine");
    assert!(matches!(publish(&dir), Err(PublishError::IntoTheBook(_))) && matches!(publish(&dir.join("Doc/power")), Err(PublishError::IntoTheBook(_))));

    let list = "- one **two**\n- three\n    - four\n\n1. five\n\n> [!WARNING]\n> six\n";
    assert_eq!(words(&pdf::parse("Doc/README.md", list, &dir, &labels(), &draw)), "one two|three/four/five/Warning/six");
    let font = crate::font::get_font("", false, false, &[]);
    for chapters in [1, 50, 51, 52, 53, 130, 400] {
        let made: Vec<pdf::Chapter> = (0..chapters).map(|_| pdf::Chapter::default()).collect();
        assert_eq!(pdf::contents_pages("Board", "Contents", &made, &font).len() as i32, pdf::front_pages(chapters), "{chapters} chapters: every page number and link follows from this count");
    }
    let _ = fs::remove_dir_all(&dir);
}
