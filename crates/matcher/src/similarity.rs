//! Title similarity: token-set Jaro-Winkler and normalised Levenshtein.
//!
//! Both inputs are the normalised form from [`bakalibrary_parse::normalize`]:
//! lowercased ASCII words separated by single spaces. The score of a title
//! pair is the higher of the two measures (PLAN section 5.3):
//!
//! * token-set Jaro-Winkler compares the two token multisets in sorted order
//!   after removing the words they share, so word order and an extra subtitle
//!   cost little;
//! * normalised Levenshtein catches a misspelled or differently transliterated
//!   single word that Jaro-Winkler would otherwise reward for its prefix.
//!
//! The library is `strsim`; `docs/spikes/similarity-scorer.md` compares it
//! with Python `rapidfuzz` on the corpus sample.

use std::cmp::Ordering;

/// Similarity of two normalised titles, in `[0, 1]`.
#[must_use]
pub fn title_similarity(left: &str, right: &str) -> f64 {
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let token_set = token_set_jaro_winkler(left, right);
    let levenshtein = strsim::normalized_levenshtein(left, right);
    token_set.max(levenshtein)
}

/// Jaro-Winkler over the sorted token sets of two normalised titles.
///
/// Shared tokens are matched once each and placed first; the remaining tokens
/// of each side follow in order. `kaguya sama ultra romantic` and
/// `kaguya sama wa kokurasetai ultra romantic` therefore compare as
/// `kaguya romantic sama ultra` against `kaguya kokurasetai romantic sama ultra`,
/// rather than as two strings whose second word already differs.
#[must_use]
pub fn token_set_jaro_winkler(left: &str, right: &str) -> f64 {
    let mut left_tokens: Vec<&str> = left.split_whitespace().collect();
    let mut right_tokens: Vec<&str> = right.split_whitespace().collect();
    if left_tokens.is_empty() || right_tokens.is_empty() {
        return 0.0;
    }
    left_tokens.sort_unstable();
    right_tokens.sort_unstable();

    let (shared, left_only, right_only) = partition_tokens(&left_tokens, &right_tokens);
    if left_only.is_empty() && right_only.is_empty() {
        return if shared.is_empty() { 0.0 } else { 1.0 };
    }
    let left_set = join(&shared, &left_only);
    let right_set = join(&shared, &right_only);
    strsim::jaro_winkler(&left_set, &right_set)
}

/// Split two sorted token lists into the shared tokens, the left-only tokens
/// and the right-only tokens.
fn partition_tokens<'a>(
    left: &[&'a str],
    right: &[&'a str],
) -> (Vec<&'a str>, Vec<&'a str>, Vec<&'a str>) {
    let mut shared = Vec::new();
    let mut left_only = Vec::new();
    let mut right_only = Vec::new();
    let (mut left_index, mut right_index) = (0, 0);
    while left_index < left.len() && right_index < right.len() {
        match left[left_index].cmp(right[right_index]) {
            Ordering::Less => {
                left_only.push(left[left_index]);
                left_index += 1;
            }
            Ordering::Greater => {
                right_only.push(right[right_index]);
                right_index += 1;
            }
            Ordering::Equal => {
                shared.push(left[left_index]);
                left_index += 1;
                right_index += 1;
            }
        }
    }
    left_only.extend_from_slice(&left[left_index..]);
    right_only.extend_from_slice(&right[right_index..]);
    (shared, left_only, right_only)
}

/// Join the shared tokens and one side's remaining tokens into one string.
fn join(shared: &[&str], rest: &[&str]) -> String {
    let mut joined =
        String::with_capacity(shared.iter().chain(rest).map(|token| token.len() + 1).sum());
    for token in shared.iter().chain(rest) {
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(token);
    }
    joined
}
