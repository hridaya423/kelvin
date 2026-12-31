use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Same(String),
    Removed(String),
    Added(String),
}

fn blocks(text: &str) -> Vec<&str> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_GFM;
    let mut starts = vec![0];
    let mut depth = 0usize;
    let mut lists = 0usize;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        let outermost = depth == lists && lists <= 1;
        match event {
            Event::Start(Tag::List(_)) if outermost && lists == 0 => lists = 1,
            Event::End(TagEnd::List(_)) if depth == 1 && lists == 1 => lists = 0,
            Event::Start(_) | Event::Rule if outermost => starts.push(text[..range.start].rfind('\n').map_or(0, |at| at + 1)),
            _ => {}
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    starts.push(text.len());
    starts.dedup();
    starts.windows(2).map(|ends| &text[ends[0]..ends[1]]).filter(|block| !block.trim().is_empty()).collect()
}

pub fn changes(old: &str, new: &str) -> Vec<Change> {
    let (old, new) = (blocks(old), blocks(new));
    let same = |a: usize, b: usize| old[a].trim() == new[b].trim();
    let mut longest = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for a in (0..old.len()).rev() {
        for b in (0..new.len()).rev() {
            longest[a][b] = if same(a, b) { longest[a + 1][b + 1] + 1 } else { longest[a + 1][b].max(longest[a][b + 1]) };
        }
    }
    let mut found: Vec<Change> = Vec::new();
    let mut add = |change: Change| match (found.last_mut(), change) {
        (Some(Change::Same(held)), Change::Same(more)) | (Some(Change::Removed(held)), Change::Removed(more)) | (Some(Change::Added(held)), Change::Added(more)) => {
            if !held.ends_with('\n') {
                held.push('\n');
            }
            held.push_str(&more);
        }
        (_, change) => found.push(change),
    };
    let (mut a, mut b) = (0, 0);
    while a < old.len() || b < new.len() {
        if a < old.len() && b < new.len() && same(a, b) {
            add(Change::Same(new[b].to_owned()));
            (a, b) = (a + 1, b + 1);
        } else if b == new.len() || a < old.len() && longest[a + 1][b] >= longest[a][b + 1] {
            add(Change::Removed(old[a].to_owned()));
            a += 1;
        } else {
            add(Change::Added(new[b].to_owned()));
            b += 1;
        }
    }
    found
}
