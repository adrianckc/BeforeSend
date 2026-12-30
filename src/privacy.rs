//! Deliberately limited, non-reproducing text hints. Never return a match.
use crate::Report;
use regex::Regex;
use std::sync::OnceLock;

static EMAIL: OnceLock<Regex> = OnceLock::new();
static CARD: OnceLock<Regex> = OnceLock::new();

fn luhn(digits: &[u8]) -> bool {
    if !(13..=19).contains(&digits.len()) || digits.iter().all(|d| *d == digits[0]) {
        return false;
    }
    digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            let n = d - b'0';
            if i % 2 == 1 {
                let doubled = n * 2;
                if doubled > 9 { doubled - 9 } else { doubled }
            } else {
                n
            }
        })
        .map(u32::from)
        .sum::<u32>()
        .is_multiple_of(10)
}

fn card_hint(s: &str) -> bool {
    let re = CARD.get_or_init(|| Regex::new(r"[0-9](?:[ -]?[0-9]){12,18}").unwrap());
    let b = s.as_bytes();
    re.find_iter(s).any(|m| {
        // Do not classify a substring of a longer uninterrupted digit run,
        // including one separated by the same allowed formatting characters.
        let left = &b[..m.start()];
        let right = &b[m.end()..];
        let left_digit = left.last().is_some_and(u8::is_ascii_digit)
            || (left.last().is_some_and(|c| matches!(c, b' ' | b'-'))
                && left.len() >= 2
                && left[left.len() - 2].is_ascii_digit());
        let right_digit = right.first().is_some_and(u8::is_ascii_digit)
            || (right.first().is_some_and(|c| matches!(c, b' ' | b'-'))
                && right.get(1).is_some_and(u8::is_ascii_digit));
        !left_digit
            && !right_digit
            && luhn(
                &m.as_str()
                    .bytes()
                    .filter(u8::is_ascii_digit)
                    .collect::<Vec<_>>(),
            )
    })
}

pub(crate) fn scan_text(r: &mut Report, s: &str, loc: &str) {
    let email = EMAIL.get_or_init(|| Regex::new(r"(?i-u)[a-z0-9.!#$%&'*+/=?^_{}|~-]{1,64}@[a-z0-9](?:[a-z0-9-]{0,62}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,62}[a-z0-9])?)*\.[a-z]{2,63}").unwrap());
    if email.is_match(s) {
        r.add(
            "possible_email",
            "review",
            loc,
            "An email-address-like pattern is present; the matched address is not quoted by this finding.",
            "Check whether contact details are intended for the recipient.",
        );
    }
    if card_hint(s) {
        r.add("possible_payment_card","high",loc,"A 13–19 digit number passed a payment-card checksum heuristic. This is not proof of a card; the matched number is not quoted by this finding.","Review the source locally for unintended payment details before sharing.");
    }
}
