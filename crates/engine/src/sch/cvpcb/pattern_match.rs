// Port of KiCad 10.0.8 common/eda_pattern_match.cpp: the anchored wildcard matcher and EDA_COMBINED_MATCHER with CTX_LIBITEM.

use regex::Regex;

const TO_REPLACE: &str = ".*+?^${}()|[]/\\";

pub struct SearchTerm {
    pub text: String,
    pub score: i32,
    pub is_name: bool,
}

impl SearchTerm {
    pub fn new(text: &str, score: i32, is_name: bool) -> SearchTerm {
        SearchTerm { text: text.to_string(), score, is_name }
    }
}

fn wildcard_regex(pattern: &str, anchored: bool) -> String {
    let mut regex = String::new();
    if anchored {
        regex.push('^');
    }
    for c in pattern.chars() {
        match c {
            '?' => regex.push('.'),
            '*' => regex.push_str(".*"),
            '/' => regex.push('/'),
            c if TO_REPLACE.contains(c) => {
                regex.push('\\');
                regex.push(c);
            }
            c => regex.push(c),
        }
    }
    if anchored {
        regex.push('$');
    }
    regex
}

/// `EDA_PATTERN_MATCH_WILDCARD_ANCHORED`.
pub struct WildcardAnchored {
    pattern: String,
    regex: Option<Regex>,
}

impl WildcardAnchored {
    pub fn new(pattern: &str) -> WildcardAnchored {
        WildcardAnchored { pattern: pattern.to_string(), regex: Regex::new(&wildcard_regex(pattern, true)).ok() }
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// `Find`: a compiled expression matches the whole candidate; an expression that did not compile falls back to the
    /// pattern as a substring, as `EDA_PATTERN_MATCH_REGEX::Find` does.
    pub fn find(&self, candidate: &str) -> bool {
        match &self.regex {
            Some(regex) => regex.is_match(candidate),
            None => candidate.contains(&self.pattern),
        }
    }
}

enum Relation {
    Lt,
    Le,
    Eq,
    Ge,
    Gt,
    Any,
}

enum Matcher {
    Regex(Regex),
    Wildcard(Regex),
    Relational { key: String, relation: Relation, value: f64 },
    Substring(String),
}

const UNITS: &[(&str, f64)] = &[
    ("p", 1e-12),
    ("n", 1e-9),
    ("u", 1e-6),
    ("m", 1e-3),
    ("", 1.0),
    ("k", 1e3),
    ("meg", 1e6),
    ("g", 1e9),
    ("t", 1e12),
    ("ki", 1024.0),
    ("mi", 1048576.0),
    ("gi", 1073741824.0),
    ("ti", 1099511627776.0),
];

fn unit(name: &str) -> Option<f64> {
    UNITS.iter().find(|(unit, _)| *unit == name).map(|(_, factor)| *factor)
}

impl Matcher {
    /// `EDA_PATTERN_MATCH_REGEX::SetPattern`: an explicit expression, `^...$` or `/.../`.
    fn regex(pattern: &str) -> Option<Matcher> {
        let source = if pattern.starts_with('^') && pattern.ends_with('$') {
            pattern.to_string()
        } else if let Some(rest) = pattern.strip_prefix('/') {
            rest.strip_suffix('/').unwrap_or(rest).to_string()
        } else {
            return None;
        };
        Regex::new(&source).ok().map(Matcher::Regex)
    }

    /// `EDA_PATTERN_MATCH_WILDCARD::SetPattern`.
    fn wildcard(pattern: &str) -> Option<Matcher> {
        Regex::new(&wildcard_regex(pattern, false)).ok().map(Matcher::Wildcard)
    }

    /// `EDA_PATTERN_MATCH_RELATIONAL::SetPattern`.
    fn relational(pattern: &str) -> Option<Matcher> {
        let expression = Regex::new(r"^(\w+)(<=|>=|<|=|>)([-+]?[\d.]*)(\w*)$").expect("the expression is valid");
        let captures = expression.captures(pattern)?;
        let relation = match &captures[2] {
            "<" => Relation::Lt,
            "<=" => Relation::Le,
            "=" => Relation::Eq,
            ">=" => Relation::Ge,
            _ => Relation::Gt,
        };
        let (value, relation) = if captures[3].is_empty() { (0.0, Relation::Any) } else { (captures[3].parse::<f64>().ok()?, relation) };
        let value = value * unit(&captures[4].to_lowercase())?;
        Some(Matcher::Relational { key: captures[1].to_lowercase(), relation, value })
    }

    /// The start of the first match in the candidate.
    fn find(&self, candidate: &str) -> Option<usize> {
        match self {
            Matcher::Regex(regex) | Matcher::Wildcard(regex) => regex.find(candidate).map(|found| found.start()),
            Matcher::Substring(pattern) => candidate.find(pattern.as_str()),
            Matcher::Relational { key, relation, value } => {
                let description = Regex::new(r"(\w+)[=:]([-+]?[\d.]+)(\w*)").expect("the expression is valid");
                let mut position = 0;
                for token in candidate.split([' ', '\t', '\r', '\n']).filter(|token| !token.is_empty()) {
                    let offset = candidate[position..].find(token).map_or(position, |found| found + position);
                    position = offset + token.len();
                    let Some(captures) = description.captures(token) else { continue };
                    if captures[1].to_lowercase() != *key {
                        continue;
                    }
                    let Ok(mut parsed) = captures[2].parse::<f64>() else { continue };
                    if let Some(factor) = unit(&captures[3].to_lowercase()) {
                        parsed *= factor;
                    }
                    let hit = match relation {
                        Relation::Lt => parsed < *value,
                        Relation::Le => parsed <= *value,
                        Relation::Eq => parsed == *value,
                        Relation::Ge => parsed >= *value,
                        Relation::Gt => parsed > *value,
                        Relation::Any => true,
                    };
                    if hit {
                        return Some(offset);
                    }
                }
                None
            }
        }
    }
}

/// `EDA_COMBINED_MATCHER( aPattern, CTX_LIBITEM )`.
pub struct CombinedMatcher {
    pattern: String,
    matchers: Vec<Matcher>,
}

impl CombinedMatcher {
    pub fn new(pattern: &str) -> CombinedMatcher {
        let matchers = [Matcher::regex(pattern), Matcher::wildcard(pattern), Matcher::relational(pattern), Some(Matcher::Substring(pattern.to_string()))]
            .into_iter()
            .flatten()
            .collect();
        CombinedMatcher { pattern: pattern.to_string(), matchers }
    }

    fn find(&self, term: &str) -> Option<usize> {
        self.matchers.iter().filter_map(|matcher| matcher.find(term)).min()
    }

    /// `ScoreTerms`: the terms are normalised first, as the first call does.
    pub fn score_terms(&self, terms: &[SearchTerm]) -> i32 {
        let mut score = 0;
        for term in terms {
            let text: String = term.text.to_lowercase().trim().chars().take(1000).collect();
            if self.pattern == text {
                score += 8 * term.score;
            } else if let Some(position) = self.find(&text) {
                score += if position == 0 { 2 * term.score } else { term.score };
            }
        }
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchored_wildcard_matches_the_whole_name() {
        assert!(WildcardAnchored::new("r_*").find("r_0805_2012metric"));
        assert!(!WildcardAnchored::new("r_").find("r_0805"));
        assert!(WildcardAnchored::new("c?").find("c1"));
    }

    #[test]
    fn combined_matcher_scores_like_the_library_search() {
        let terms = [SearchTerm::new("R_0805", 8, true), SearchTerm::new("Resistor_SMD:R_0805", 16, true), SearchTerm::new("chip resistor", 1, false)];
        assert_eq!(CombinedMatcher::new("r_0805").score_terms(&terms), 8 * 8 + 16);
        assert_eq!(CombinedMatcher::new("0805").score_terms(&terms), 8 + 16);
        assert_eq!(CombinedMatcher::new("capacitor").score_terms(&terms), 0);
    }
}
