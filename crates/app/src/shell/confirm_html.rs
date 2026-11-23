// Port of KiCad 10.0.8 common/dialogs/html_message_box.cpp (HTML_MESSAGE_BOX::AddHTML_Text: the paragraphs, the bulleted lists and the bold words of the text) in Kelvin's look.

use rune::{El, col, row, text};

use crate::theme::{Colors, text as ty};

const BULLET: &str = "\u{2022}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub bold: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Paragraph(Vec<Piece>),
    Item(Vec<Piece>),
}

impl Block {
    fn pieces(&self) -> &[Piece] {
        match self {
            Block::Paragraph(pieces) | Block::Item(pieces) => pieces,
        }
    }
}

pub fn escape(plain: &str) -> String {
    plain.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn parse(html: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut open: Option<Block> = None;
    let (mut in_item, mut bold) = (false, false);
    let mut word = String::new();
    let mut rest = html;
    let flush = |open: &mut Option<Block>, word: &mut String, bold: bool, in_item: bool| {
        if word.is_empty() {
            return;
        }
        let piece = Piece { text: std::mem::take(word), bold };
        match open {
            Some(Block::Paragraph(pieces) | Block::Item(pieces)) => pieces.push(piece),
            None => *open = Some(if in_item { Block::Item(vec![piece]) } else { Block::Paragraph(vec![piece]) }),
        }
    };
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            let Some(end) = rest.find('>') else { break };
            let tag = rest[1..end].trim().to_ascii_lowercase();
            rest = &rest[end + 1..];
            match tag.as_str() {
                "b" | "/b" => {
                    flush(&mut open, &mut word, bold, in_item);
                    bold = tag == "b";
                }
                _ => {
                    flush(&mut open, &mut word, bold, in_item);
                    if matches!(tag.as_str(), "p" | "/p" | "li" | "/li" | "ul" | "/ul" | "br" | "br/") {
                        blocks.extend(open.take());
                    }
                    match tag.as_str() {
                        "li" => in_item = true,
                        "/li" | "/ul" => in_item = false,
                        _ => {}
                    }
                }
            }
        } else if c == '\n' {
            flush(&mut open, &mut word, bold, in_item);
            blocks.extend(open.take());
            rest = &rest[1..];
        } else if rest.starts_with('&') {
            let entity = [("&amp;", '&'), ("&lt;", '<'), ("&gt;", '>')].into_iter().find(|(name, _)| rest.starts_with(name));
            match entity {
                Some((name, decoded)) => {
                    word.push(decoded);
                    rest = &rest[name.len()..];
                }
                None => {
                    word.push('&');
                    rest = &rest[1..];
                }
            }
        } else {
            word.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    flush(&mut open, &mut word, bold, in_item);
    blocks.extend(open);
    blocks
}

pub fn plain(blocks: &[Block]) -> String {
    let lines: Vec<String> = blocks
        .iter()
        .map(|block| {
            let words: String = block.pieces().iter().map(|piece| piece.text.as_str()).collect();
            match block {
                Block::Paragraph(_) => words,
                Block::Item(_) => format!("{BULLET} {words}"),
            }
        })
        .collect();
    lines.join("\n")
}

fn pieces(c: &Colors, pieces: &[Piece]) -> El {
    let last = pieces.len().saturating_sub(1);
    row().gap(0.0).children(pieces.iter().enumerate().map(|(at, piece)| {
        let words = text(piece.text.clone()).font(if piece.bold { ty::BODY_STRONG } else { ty::BODY }).color(c.ink);
        if at == last { words.wrap().grow(1.0).min_w(0.0) } else { words }
    }))
}

pub fn view(c: &Colors, blocks: &[Block]) -> El {
    col().gap(8.0).children(blocks.iter().map(|block| match block {
        Block::Paragraph(items) => pieces(c, items),
        Block::Item(items) => row().gap(8.0).pl(12.0).child(text(BULLET).font(ty::BODY).color(c.ink_muted)).child(pieces(c, items).grow(1.0).min_w(0.0)),
    }))
}

#[cfg(test)]
mod tests {
    use super::{Block, Piece, parse, plain};

    fn piece(text: &str, bold: bool) -> Piece {
        Piece { text: text.to_owned(), bold }
    }

    #[test]
    fn the_paragraphs_the_bulleted_list_and_the_bold_names_of_the_apply_layout_summary_parse() {
        let blocks = parse("<p>Applied to 1 of 2 group(s).</p><p>The following groups could not be processed:</p><ul><li><b>Left</b>: no layout &amp; no tracks</li><li><b>(unnamed group)</b>: empty</li></ul>");
        assert_eq!(
            blocks,
            vec![
                Block::Paragraph(vec![piece("Applied to 1 of 2 group(s).", false)]),
                Block::Paragraph(vec![piece("The following groups could not be processed:", false)]),
                Block::Item(vec![piece("Left", true), piece(": no layout & no tracks", false)]),
                Block::Item(vec![piece("(unnamed group)", true), piece(": empty", false)]),
            ]
        );
        assert_eq!(plain(&blocks).lines().last(), Some("\u{2022} (unnamed group): empty"));
        assert_eq!(parse("one\ntwo"), vec![Block::Paragraph(vec![piece("one", false)]), Block::Paragraph(vec![piece("two", false)])], "a plain text line is a paragraph");
    }
}
