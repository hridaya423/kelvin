use super::view::SPICE_FUNCTIONS;

const MOST: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    pub insert: String,
    pub start: usize,
}

fn vector_name(signal: &str) -> &str {
    signal.split(" (").next().unwrap_or(signal)
}

pub fn completions(text: &str, signals: &[String]) -> Vec<Completion> {
    let boundaries: Vec<usize> = std::iter::once(0).chain(text.char_indices().filter(|(_, c)| " +-*^,(<>=!&|".contains(*c)).map(|(at, c)| at + c.len_utf8())).collect();
    let candidates = signals
        .iter()
        .map(|signal| (vector_name(signal).to_owned(), vector_name(signal).to_owned()))
        .chain(SPICE_FUNCTIONS.iter().map(|function| ((*function).to_owned(), format!("{}(", function.split('(').next().unwrap_or(function)))));
    let mut found: Vec<Completion> = Vec::new();
    for (label, insert) in candidates {
        let start = boundaries.iter().copied().find(|&start| {
            let typed = &text[start..];
            !typed.is_empty() && insert.len() > typed.len() && insert.to_lowercase().starts_with(&typed.to_lowercase())
        });
        if let Some(start) = start.filter(|_| !found.iter().any(|known| known.insert == insert)) {
            found.push(Completion { label, insert, start });
        }
        if found.len() == MOST {
            break;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(text: &str) -> Vec<String> {
        completions(text, &["V(/out) (gain)".to_owned(), "V(/in)".to_owned(), "I(R1)".to_owned()]).into_iter().map(|c| c.label).collect()
    }

#[test]
    fn completions_for_the_last_word() {
        let cases: &[(&str, &str, &[&str])] = &[
            ("the_last_word_completes_to_the_vectors_and_the_functions_of_spice", "V(/o", &["V(/out)"]),
            ("the_last_word_completes_to_the_vectors_and_the_functions_of_spice", "V(/out) / sq", &["sqrt(x)"]),
            ("the_last_word_completes_to_the_vectors_and_the_functions_of_spice", "2 * V(/i", &["V(/in)"]),
            ("the_last_word_completes_to_the_vectors_and_the_functions_of_spice", "ab", &["abs(x)"]),
            ("the_last_word_completes_to_the_vectors_and_the_functions_of_spice", "atan(x", &[]),
            ("the_last_word_completes_to_the_vectors_and_the_functions_of_spice", "", &[]),
        ];
        for (label, text, expected) in cases {
            assert_eq!(labels(text), expected.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "{label}");
        }
        let label = "a_completion_replaces_the_typed_word_and_a_function_opens_its_bracket";
        let found = completions("V(/out) / sq", &[]);
        assert_eq!((found[0].start, found[0].insert.as_str()), (10, "sqrt("), "{label}");
        assert_eq!(completions("1 + V(/o", &["V(/out)".to_owned()])[0].start, 4, "{label}");
    }

}
