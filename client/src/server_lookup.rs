//! What the Add a server field found: a typed code, name or address asked of
//! every rendezvous in the list, and the order the matches are offered in.

use crate::protocol::rendezvous::{DiscoverEntry, join_code};
use crate::session::SessionMode;

/// More than this is a list to browse, not a lookup.
pub(crate) const MAX_MATCHES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Typed {
    Empty,
    Address(String),
    /// What a rendezvous resolves: the join code the typed name or code makes.
    Code(String),
}

pub(crate) fn classify(typed: &str) -> Typed {
    let typed = typed.trim();
    if typed.is_empty() {
        Typed::Empty
    } else if typed.contains("://") {
        Typed::Address(typed.to_string())
    } else {
        Typed::Code(join_code(typed).unwrap_or_else(|| typed.to_lowercase()))
    }
}

/// One rendezvous's answer for one code.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Answer {
    Found(DiscoverEntry),
    Missing,
    Unreachable(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Match {
    pub rendezvous: String,
    pub entry: DiscoverEntry,
    /// The rendezvous resolved the code itself, rather than a listed name resembling it.
    pub exact: bool,
}

impl Match {
    pub(crate) fn key(&self) -> String {
        format!("{} {}", self.rendezvous, self.entry.shortcode)
    }

    pub(crate) fn mode(&self) -> SessionMode {
        SessionMode::ByCode {
            rendezvous_url: self.rendezvous.clone(),
            code: self.entry.shortcode.clone(),
        }
    }

    pub(crate) fn name(&self) -> &str {
        self.entry.name.as_deref().unwrap_or(&self.entry.shortcode)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outcome {
    /// `on` of the `of` rendezvous resolved the code exactly.
    Found {
        on: usize,
        of: usize,
        matches: Vec<Match>,
    },
    NoMatch {
        of: usize,
    },
    Unreachable {
        of: usize,
    },
}

/// Exact answers first, then listed hosts whose name resembles what was typed.
pub(crate) fn outcome(
    code: &str,
    typed: &str,
    answers: &[(String, Answer)],
    listed: &[(String, DiscoverEntry)],
) -> Outcome {
    let of = answers.len();
    let mut exact: Vec<Match> = answers
        .iter()
        .filter_map(|(rendezvous, answer)| match answer {
            Answer::Found(entry) => Some(Match {
                rendezvous: rendezvous.clone(),
                entry: entry.clone(),
                exact: true,
            }),
            _ => None,
        })
        .collect();
    exact.sort_by_key(|m| m.entry.idle_secs);
    let on = exact.len();
    let mut matches = exact;
    let mut similar: Vec<(u8, Match)> = listed
        .iter()
        .filter_map(|(rendezvous, entry)| {
            let score = resemblance(code, typed, entry)?;
            Some((
                score,
                Match {
                    rendezvous: rendezvous.clone(),
                    entry: entry.clone(),
                    exact: false,
                },
            ))
        })
        .collect();
    similar.sort_by(|(a, x), (b, y)| {
        a.cmp(b)
            .then(x.entry.idle_secs.cmp(&y.entry.idle_secs))
            .then_with(|| x.name().to_lowercase().cmp(&y.name().to_lowercase()))
    });
    for (_, found) in similar {
        if !matches.iter().any(|m| m.key() == found.key()) {
            matches.push(found);
        }
    }
    matches.truncate(MAX_MATCHES);
    if !matches.is_empty() {
        Outcome::Found { on, of, matches }
    } else if of > 0
        && answers
            .iter()
            .all(|(_, a)| matches!(a, Answer::Unreachable(_)))
    {
        Outcome::Unreachable { of }
    } else {
        Outcome::NoMatch { of }
    }
}

/// Lower is closer; `None` does not resemble it at all.
fn resemblance(code: &str, typed: &str, entry: &DiscoverEntry) -> Option<u8> {
    let name_code = entry.name.as_deref().and_then(join_code);
    let typed = typed.trim().to_lowercase();
    if entry.shortcode == code || name_code.as_deref() == Some(code) {
        Some(0)
    } else if entry.shortcode.starts_with(code)
        || name_code.as_deref().is_some_and(|n| n.starts_with(code))
    {
        Some(1)
    } else if entry.shortcode.contains(code)
        || entry
            .name
            .as_deref()
            .is_some_and(|n| n.to_lowercase().contains(&typed))
    {
        Some(2)
    } else {
        None
    }
}

/// Arrow keys over a list: wraps at both ends, and an empty list has nothing to select.
pub(crate) fn step(selected: usize, len: usize, down: bool) -> usize {
    match (len, down) {
        (0, _) => 0,
        (_, true) => (selected + 1) % len,
        (_, false) => (selected + len - 1) % len,
    }
}

/// Rows a filter keeps: name, code, description or rendezvous, case ignored.
pub(crate) fn filtered<'a>(
    hosts: &'a [(String, DiscoverEntry)],
    filter: &str,
) -> Vec<&'a (String, DiscoverEntry)> {
    let needle = filter.trim().to_lowercase();
    hosts
        .iter()
        .filter(|(rendezvous, entry)| {
            needle.is_empty()
                || entry.shortcode.contains(&needle)
                || [
                    entry.name.as_deref(),
                    entry.description.as_deref(),
                    Some(rendezvous),
                ]
                .into_iter()
                .flatten()
                .any(|text| text.to_lowercase().contains(&needle))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(code: &str, name: Option<&str>, idle: u64) -> DiscoverEntry {
        DiscoverEntry {
            shortcode: code.into(),
            name: name.map(Into::into),
            description: None,
            idle_secs: idle,
            transport_key: None,
            transport_addrs: Vec::new(),
            relay_url: None,
            location: None,
        }
    }

    #[test]
    fn a_scheme_is_an_address_and_a_name_becomes_its_code() {
        assert_eq!(classify("  "), Typed::Empty);
        assert_eq!(
            classify("quic://abc@1.2.3.4:9001"),
            Typed::Address("quic://abc@1.2.3.4:9001".into())
        );
        assert_eq!(
            classify("Purple Fox Lounge"),
            Typed::Code("purple-fox-lounge".into())
        );
        assert_eq!(
            classify("purple-fox-42"),
            Typed::Code("purple-fox-42".into())
        );
    }

    #[test]
    fn exact_answers_come_first_and_are_counted_per_rendezvous() {
        let answers = vec![
            ("ws://a".into(), Answer::Found(entry("fox", None, 30))),
            ("ws://b".into(), Answer::Missing),
            ("ws://c".into(), Answer::Found(entry("fox", None, 2))),
        ];
        let listed = vec![("ws://b".into(), entry("foxglove", Some("Foxglove"), 0))];
        let Outcome::Found { on, of, matches } = outcome("fox", "fox", &answers, &listed) else {
            panic!("expected matches");
        };
        assert_eq!((on, of), (2, 3));
        let keys: Vec<_> = matches.iter().map(Match::key).collect();
        assert_eq!(keys, ["ws://c fox", "ws://a fox", "ws://b foxglove"]);
        assert!(matches[0].exact && !matches[2].exact);
    }

    #[test]
    fn a_listed_host_already_found_exactly_is_not_offered_twice() {
        let answers = vec![("ws://a".into(), Answer::Found(entry("fox", None, 0)))];
        let listed = vec![("ws://a".into(), entry("fox", Some("Fox"), 0))];
        let Outcome::Found { matches, .. } = outcome("fox", "fox", &answers, &listed) else {
            panic!("expected matches");
        };
        assert_eq!(matches.len(), 1);
    }

    #[test]
    fn similar_names_rank_prefix_before_substring() {
        let answers = vec![("ws://a".into(), Answer::Missing)];
        let listed = vec![
            (
                "ws://a".into(),
                entry("big-fox-den", Some("Big Fox Den"), 0),
            ),
            ("ws://a".into(), entry("fox-trot", Some("Fox Trot"), 9)),
        ];
        let Outcome::Found { on, matches, .. } = outcome("fox", "Fox", &answers, &listed) else {
            panic!("expected matches");
        };
        assert_eq!(on, 0);
        assert_eq!(matches[0].entry.shortcode, "fox-trot");
        assert_eq!(matches[1].entry.shortcode, "big-fox-den");
    }

    #[test]
    fn nothing_found_says_whether_anyone_answered() {
        let missing = vec![
            ("ws://a".into(), Answer::Missing),
            ("ws://b".into(), Answer::Unreachable("refused".into())),
        ];
        assert_eq!(outcome("x", "x", &missing, &[]), Outcome::NoMatch { of: 2 });
        let down = vec![("ws://b".into(), Answer::Unreachable("refused".into()))];
        assert_eq!(
            outcome("x", "x", &down, &[]),
            Outcome::Unreachable { of: 1 }
        );
    }

    #[test]
    fn matches_are_capped() {
        let answers = vec![("ws://a".into(), Answer::Missing)];
        let listed: Vec<_> = (0..10)
            .map(|i| ("ws://a".to_string(), entry(&format!("fox-{i}"), None, i)))
            .collect();
        let Outcome::Found { matches, .. } = outcome("fox", "fox", &answers, &listed) else {
            panic!("expected matches");
        };
        assert_eq!(matches.len(), MAX_MATCHES);
    }

    #[test]
    fn arrow_keys_wrap() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn a_filter_reads_names_descriptions_and_the_rendezvous() {
        let mut described = entry("owl", Some("Night Owls"), 0);
        described.description = Some("Late-night games".into());
        let hosts = vec![
            ("ws://a".to_string(), entry("fox", Some("Purple Fox"), 0)),
            ("ws://rdv.b".to_string(), described),
        ];
        assert_eq!(filtered(&hosts, "").len(), 2);
        assert_eq!(filtered(&hosts, "purple")[0].1.shortcode, "fox");
        assert_eq!(filtered(&hosts, "GAMES")[0].1.shortcode, "owl");
        assert_eq!(filtered(&hosts, "rdv.b")[0].1.shortcode, "owl");
    }
}
