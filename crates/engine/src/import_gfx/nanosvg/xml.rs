// Port of KiCad 10.0.8 thirdparty/nanosvg/nanosvg.cpp (nsvg__parseContent, nsvg__parseElement, nsvg__parseXML).

use super::scalar::is_space;

const MAX_ATTRIBS: usize = 256;

pub(super) enum Event<'a> {
    Start { name: &'a [u8], attrs: Vec<(&'a [u8], &'a [u8])> },
    End { name: &'a [u8] },
    Content(&'a [u8]),
}

fn skip_space(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && is_space(s[i]) {
        i += 1;
    }
    i
}

fn element<'a>(s: &'a [u8], events: &mut Vec<Event<'a>>) {
    let mut i = skip_space(s, 0);
    let (mut start, mut end) = (false, false);
    if s.get(i) == Some(&b'/') {
        i += 1;
        end = true;
    } else {
        start = true;
    }
    if i >= s.len() || matches!(s[i], b'?' | b'!') {
        return;
    }
    let name_start = i;
    while i < s.len() && !is_space(s[i]) {
        i += 1;
    }
    let name = &s[name_start..i];
    if i < s.len() {
        i += 1;
    }
    let mut attrs: Vec<(&[u8], &[u8])> = Vec::new();
    let mut count = 0;
    while !end && i < s.len() && count < MAX_ATTRIBS - 3 {
        i = skip_space(s, i);
        if i >= s.len() {
            break;
        }
        if s[i] == b'/' {
            end = true;
            break;
        }
        let attr_start = i;
        while i < s.len() && !is_space(s[i]) && s[i] != b'=' {
            i += 1;
        }
        let attr_name = &s[attr_start..i];
        if i < s.len() {
            i += 1;
        }
        while i < s.len() && s[i] != b'"' && s[i] != b'\'' {
            i += 1;
        }
        if i >= s.len() {
            break;
        }
        let quote = s[i];
        i += 1;
        let value_start = i;
        while i < s.len() && s[i] != quote {
            i += 1;
        }
        let value = &s[value_start..i];
        if i < s.len() {
            i += 1;
        }
        attrs.push((attr_name, value));
        count += 2;
    }
    if start {
        events.push(Event::Start { name, attrs });
    }
    if end {
        events.push(Event::End { name });
    }
}

pub(super) fn parse_xml(input: &[u8]) -> Vec<Event<'_>> {
    let mut events = Vec::new();
    let (mut mark, mut in_tag) = (0, false);
    for (i, &c) in input.iter().enumerate() {
        if c == b'<' && !in_tag {
            let content = &input[mark..i];
            let trimmed = &content[skip_space(content, 0)..];
            if !trimmed.is_empty() {
                events.push(Event::Content(trimmed));
            }
            mark = i + 1;
            in_tag = true;
        } else if c == b'>' && in_tag {
            element(&input[mark..i], &mut events);
            mark = i + 1;
            in_tag = false;
        }
    }
    events
}
