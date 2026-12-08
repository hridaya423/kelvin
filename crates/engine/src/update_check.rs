use std::cmp::Ordering;

use serde_json::Value;

const LATEST: &str = "https://api.github.com/repos/hridaya423/kelvin/releases/latest";
const PAGES: &str = "https://github.com/hridaya423/kelvin/";
const DAY: u64 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub page: String,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

#[derive(Debug, PartialEq, Eq)]
struct Version {
    numbers: [u64; 3],
    preview: Vec<Part>,
}

impl Version {
    fn parse(text: &str) -> Option<Version> {
        let text = text.strip_prefix('v').unwrap_or(text).split('+').next()?;
        let (release, preview) = match text.split_once('-') {
            Some((release, preview)) => (release, preview.split('.').map(|part| part.parse().map_or_else(|_| Part::Word(part.to_owned()), Part::Number)).collect()),
            None => (text, Vec::new()),
        };
        let numbers = release.split('.').map(str::parse).collect::<Result<Vec<u64>, _>>().ok()?;
        Some(Version { numbers: numbers.try_into().ok()?, preview })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers.cmp(&other.numbers).then_with(|| match (self.preview.is_empty(), other.preview.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.preview.cmp(&other.preview),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| now < last || now - last >= DAY)
}

pub fn is_newer(release: &Release, current: &str) -> bool {
    release.page.starts_with(PAGES) && matches!((Version::parse(&release.version), Version::parse(current)), (Some(found), Some(running)) if found > running)
}

fn release_of(reply: &[u8]) -> Result<Release, String> {
    let reply: Value = serde_json::from_slice(reply).map_err(|error| error.to_string())?;
    let (Some(tag), Some(page)) = (reply["tag_name"].as_str(), reply["html_url"].as_str()) else {
        return Err("the reply names no release".to_owned());
    };
    Ok(Release { version: tag.strip_prefix('v').unwrap_or(tag).to_owned(), page: page.to_owned() })
}

pub fn latest_release() -> Result<Release, String> {
    if crate::offline::network_is_forbidden() {
        return Err(crate::offline::REFUSAL.to_owned());
    }
    let accept = [("Accept".to_owned(), "application/vnd.github+json".to_owned())];
    match crate::http_lib::transport::get_bytes(LATEST, &accept)? {
        (200, reply) => release_of(&reply),
        (status, _) => Err(format!("GitHub answered {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        Release { version: version.to_owned(), page: format!("{PAGES}releases/tag/v{version}") }
    }

    #[test]
    fn only_a_later_version_from_the_projects_own_page_is_newer() {
        for (found, running, newer) in [
            ("0.2.1", "0.2.0", true),
            ("0.10.0", "0.9.9", true),
            ("0.2.0", "0.2.0", false),
            ("0.1.0-preview.1", "0.2.0", false),
            ("0.2.0", "0.2.0-preview.3", true),
            ("0.2.0-preview.10", "0.2.0-preview.9", true),
            ("0.2.0-preview.1", "0.2.0", false),
            ("nightly", "0.2.0", false),
        ] {
            assert_eq!(is_newer(&release(found), running), newer, "{found} against {running}");
        }
        assert!(!is_newer(&Release { version: "9.0.0".to_owned(), page: "https://example.org/kelvin".to_owned() }, "0.2.0"));
    }

    #[test]
    fn the_reply_of_github_gives_the_tag_and_the_page() {
        let reply = br#"{"tag_name":"v0.3.0","html_url":"https://github.com/hridaya423/kelvin/releases/tag/v0.3.0","draft":false}"#;
        assert_eq!(release_of(reply).unwrap(), release("0.3.0"));
        assert!(release_of(br#"{"message":"Not Found"}"#).is_err());
    }

    #[test]
    fn one_check_a_day_and_again_when_the_clock_went_back() {
        assert!(due(None, 5));
        assert!(!due(Some(1_000), 1_000 + DAY - 1));
        assert!(due(Some(1_000), 1_000 + DAY));
        assert!(due(Some(1_000), 999));
    }
}
