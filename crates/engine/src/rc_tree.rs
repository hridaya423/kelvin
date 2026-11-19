// Port of KiCad 10.0.8 common/rc_item.cpp (RC_TREE_MODEL: rebuildTree, GetValue, PrevMarker, NextMarker).

use crate::jobs::{RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use crate::kiid::Kiid;

/// `rebuildTree` puts at most this many items of a provider in the tree.
pub const TREE_LIMIT: usize = 1000;

/// A `MARKER` node with its children: one item node for each item id that is not nil (`MAIN_ITEM` to `AUX_ITEM3`)
/// and the `COMMENT` node of an excluded marker with a comment. The texts are those of `GetValue`.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerNode {
    /// `SerializeToString` of the marker, the key of its exclusion.
    pub key: String,
    pub severity: i32,
    pub text: String,
    pub items: Vec<(Kiid, String)>,
    pub comment: Option<String>,
    message: String,
    /// `GetSeverity( GetErrorCode() )`: the severity of the test, which the text of an excluded marker names.
    code_severity: i32,
    /// The severity of the marker when no exclusion of the user covers it.
    normal: i32,
    excluded: bool,
}

impl MarkerNode {
    /// `GetValue` of the marker node: the severity of the marker, then `GetErrorMessage`. An excluded marker names the
    /// severity of its code.
    pub fn new(key: String, severity: i32, code_severity: i32, message: &str) -> MarkerNode {
        let prefix = if severity == RPT_SEVERITY_EXCLUSION {
            if code_severity == RPT_SEVERITY_WARNING { "Excluded warning: " } else { "Excluded error: " }
        } else if severity == RPT_SEVERITY_WARNING {
            "Warning: "
        } else {
            "Error: "
        };
        MarkerNode {
            key,
            severity,
            text: one_line(&format!("{prefix}{message}")),
            items: Vec::new(),
            comment: None,
            message: message.to_string(),
            code_severity,
            normal: if severity == RPT_SEVERITY_EXCLUSION { code_severity } else { severity },
            excluded: false,
        }
    }

    /// The severity of a marker that a rule sets differs from the one of its test.
    pub fn with_normal_severity(mut self, normal: i32) -> MarkerNode {
        self.normal = normal;
        self
    }

    pub fn normal_severity(&self) -> i32 {
        self.normal
    }

    /// `GetSeverity( GetErrorCode() )`: the severity of the test.
    pub fn code_severity(&self) -> i32 {
        self.code_severity
    }

    pub fn is_excluded(&self) -> bool {
        self.excluded
    }

    /// `MARKER_BASE::SetExcluded` and the text that `GetValue` then gives: the marker takes the exclusion severity or
    /// the one it had, and the comment node follows the exclusion. True when anything changed.
    pub fn set_excluded(&mut self, excluded: bool, comment: &str) -> bool {
        let comment = (excluded && !comment.is_empty()).then(|| one_line(comment));
        if self.excluded == excluded && self.comment == comment {
            return false;
        }
        self.excluded = excluded;
        self.comment = comment;
        self.restyle();
        true
    }

    /// The severity of the test changed. A marker that takes its severity from the test follows it, and the text
    /// of an excluded marker names it.
    pub fn set_code_severity(&mut self, code_severity: i32, follows_test: bool) {
        self.code_severity = code_severity;
        if follows_test {
            self.normal = code_severity;
        }
        self.restyle();
    }

    fn restyle(&mut self) {
        let severity = if self.excluded { RPT_SEVERITY_EXCLUSION } else { self.normal };
        self.severity = severity;
        self.text = MarkerNode::new(String::new(), severity, self.code_severity, &self.message).text;
    }

    /// An item node: `GetItemDescription`, empty for an item that the design does not hold.
    pub fn add_item(&mut self, uuid: Kiid, description: &str) {
        if uuid != Kiid::NIL {
            self.items.push((uuid, one_line(description)));
        }
    }

    /// The `COMMENT` node, which only an excluded marker with a comment has.
    pub fn set_comment(&mut self, excluded: bool, comment: &str) {
        self.excluded = excluded;
        if excluded && !comment.is_empty() {
            self.comment = Some(one_line(comment));
        }
    }
}

/// A notebook page of a checker dialog: its title and the marker nodes of its tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub title: String,
    pub markers: Vec<MarkerNode>,
}

fn one_line(text: &str) -> String {
    text.replace('\n', " ")
}

/// `NextMarker`: the marker after `current`, or the first one when no marker is selected; none after the last.
pub fn next_marker(count: usize, current: Option<usize>) -> Option<usize> {
    let next = current.map_or(0, |index| index + 1);
    (next < count).then_some(next)
}

/// `PrevMarker`: the marker before `current`, or the last one when no marker is selected; none before the first.
pub fn prev_marker(count: usize, current: Option<usize>) -> Option<usize> {
    match current {
        Some(index) => index.checked_sub(1),
        None => count.checked_sub(1),
    }
}

/// A notebook page title of a checker dialog: the template with its count, `N+` when a test stopped at its error
/// limit, or without the count before the first run.
pub fn tab_title(template: &str, count: Option<usize>, overflowed: bool) -> String {
    match count {
        Some(count) => template.replace("%s", &format!("{count}{}", if overflowed { "+" } else { "" })),
        None => template.replace("(%s)", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::RPT_SEVERITY_ERROR;

    #[test]
    fn navigation_stops_at_both_ends() {
        assert_eq!(next_marker(3, None), Some(0));
        assert_eq!(next_marker(3, Some(1)), Some(2));
        assert_eq!(next_marker(3, Some(2)), None);
        assert_eq!(prev_marker(3, None), Some(2));
        assert_eq!(prev_marker(3, Some(1)), Some(0));
        assert_eq!(prev_marker(3, Some(0)), None);
        assert_eq!(next_marker(0, None), None);
        assert_eq!(prev_marker(0, None), None);
    }

    #[test]
    fn marker_text_names_the_severity() {
        let node = |severity, code| MarkerNode::new(String::new(), severity, code, "Clearance violation\n(netclass)").text;
        assert_eq!(node(RPT_SEVERITY_ERROR, RPT_SEVERITY_ERROR), "Error: Clearance violation (netclass)");
        assert_eq!(node(RPT_SEVERITY_WARNING, RPT_SEVERITY_WARNING), "Warning: Clearance violation (netclass)");
        assert_eq!(node(RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING), "Excluded warning: Clearance violation (netclass)");
        assert_eq!(node(RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_ERROR), "Excluded error: Clearance violation (netclass)");
    }

    #[test]
    fn exclusion_changes_the_text_and_goes_back() {
        let mut node = MarkerNode::new("key".into(), RPT_SEVERITY_WARNING, RPT_SEVERITY_WARNING, "Clearance violation");
        assert!(node.set_excluded(true, "checked by hand"));
        assert_eq!((node.severity, node.text.as_str(), node.comment.as_deref()), (RPT_SEVERITY_EXCLUSION, "Excluded warning: Clearance violation", Some("checked by hand")));
        assert!(!node.set_excluded(true, "checked by hand"));
        node.set_code_severity(RPT_SEVERITY_ERROR, true);
        assert_eq!(node.text, "Excluded error: Clearance violation");
        assert!(node.set_excluded(false, ""));
        assert_eq!((node.severity, node.text.as_str(), node.comment.as_deref()), (RPT_SEVERITY_ERROR, "Error: Clearance violation", None));
    }

    #[test]
    fn titles_carry_the_count() {
        assert_eq!(tab_title("Violations (%s)", Some(12), false), "Violations (12)");
        assert_eq!(tab_title("Violations (%s)", Some(199), true), "Violations (199+)");
        assert_eq!(tab_title("Violations (%s)", None, false), "Violations ");
    }
}
