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

fn hkid(s: &str) -> bool {
    static ID: OnceLock<Regex> = OnceLock::new();
    ID.get_or_init(|| Regex::new(r"(?i-u)\b[A-Z]{1,2}[0-9]{6}(?:\([0-9A]\)|[0-9A]\b)").unwrap())
        .find_iter(s)
        .any(|m| {
            if s.as_bytes()
                .get(m.end())
                .is_some_and(u8::is_ascii_alphanumeric)
            {
                return false;
            }
            let mut values = m
                .as_str()
                .bytes()
                .filter(|b| !matches!(b, b'(' | b')'))
                .map(|b| {
                    if b.is_ascii_digit() {
                        b - b'0'
                    } else {
                        b.to_ascii_uppercase() - b'A' + 10
                    }
                })
                .collect::<Vec<_>>();
            if values.len() == 8 {
                values.insert(0, 36)
            }
            values
                .into_iter()
                .zip((1..=9).rev())
                .map(|(n, w)| u32::from(n) * w)
                .sum::<u32>()
                .is_multiple_of(11)
        })
}
pub(crate) fn scan_text(r: &mut Report, s: &str, loc: &str) {
    static PHONE: OnceLock<Regex> = OnceLock::new();
    static PHONE_ZH: OnceLock<Regex> = OnceLock::new();
    if hkid(s) {
        r.add(
            "possible_hkid",
            "high",
            loc,
            "An ID-like string passed the Hong Kong ID checksum.",
            "Confirm whether identity details should be shared.",
        )
    }
    if PHONE
        .get_or_init(|| {
            Regex::new(
                r"(?i-u)(?:\+852[ -]?|\b(?:tel|phone|mobile)[ :]+)[2356789][0-9]{3}[ -]?[0-9]{4}\b",
            )
            .unwrap()
        })
        .is_match(s)
        || PHONE_ZH
            .get_or_init(|| {
                // Explicit Chinese phone labels only. Never infer a contact number
                // from an arbitrary eight-digit identifier.
                Regex::new(
                    r"(?:電話|手機|手提電話|聯絡電話|聯絡號碼|电话|手机|联系电话|联系号码)[ \t　]*[:：][ \t　]*(?:\+852[ -]?)?[2356789][0-9]{3}[ -]?[0-9]{4}(?-u:\b)",
                )
                .unwrap()
            })
            .is_match(s)
    {
        r.add(
            "possible_hk_phone",
            "review",
            loc,
            "A labelled or +852 phone-like number was found.",
            "Review contact information.",
        )
    }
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
