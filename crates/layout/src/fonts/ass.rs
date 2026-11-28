//! The font families a release's ASS/SSA subtitles reference.
//!
//! Jellyfin's web player downloads every file in the fallback-font folder when
//! the ASS renderer starts, so `fonts.only_referenced` keeps only the faces a
//! release actually names (PLAN section 5.12). A family appears in a
//! `Style:` line's `Fontname` field or in a `\fn` override inside a dialogue
//! line.
//!
//! Names are compared the way libass resolves them: case-insensitively, with
//! a leading `@` dropped and runs of whitespace collapsed. The field order in
//! a style section comes from its `Format:` line, so a file that puts
//! `Fontname` somewhere other than second still parses.

use std::collections::BTreeSet;

/// The families referenced by one subtitle file, normalised by
/// [`normalize_family`].
#[must_use]
pub fn referenced_families(text: &str) -> BTreeSet<String> {
    let mut families = BTreeSet::new();
    let mut styles = false;
    let mut font_field = 1_usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(section) = section_name(line) {
            styles = section.contains("styles");
            font_field = 1;
            continue;
        }
        if styles {
            if let Some(format) = value_after(line, "Format") {
                if let Some(index) = format
                    .split(',')
                    .position(|field| field.trim().eq_ignore_ascii_case("fontname"))
                {
                    font_field = index;
                }
                continue;
            }
            if let Some(style) = value_after(line, "Style")
                && let Some(field) = style.split(',').nth(font_field)
            {
                insert_family(&mut families, field);
            }
        }
        collect_fn_tags(line, &mut families);
    }
    families
}

/// A family name prepared for matching: trimmed, without a leading `@`,
/// whitespace collapsed and lowercased.
#[must_use]
pub fn normalize_family(name: &str) -> String {
    let name = name.trim();
    let name = name.strip_prefix('@').unwrap_or(name);
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn insert_family(families: &mut BTreeSet<String>, raw: &str) {
    let name = normalize_family(raw);
    if !name.is_empty() {
        families.insert(name);
    }
}

/// `[V4+ Styles]` and the like, without brackets.
fn section_name(line: &str) -> Option<String> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    Some(inner.trim().to_ascii_lowercase())
}

/// The value of a `Key: value` line, compared case-insensitively.
fn value_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (head, rest) = line.split_once(':')?;
    head.trim().eq_ignore_ascii_case(key).then(|| rest.trim())
}

/// Every `\fn<family>` tag on one line. The name runs to the next tag, a
/// closing brace or the line end.
fn collect_fn_tags(line: &str, families: &mut BTreeSet<String>) {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index + 3 <= bytes.len() {
        if bytes[index] == b'\\'
            && bytes[index + 1].eq_ignore_ascii_case(&b'f')
            && bytes[index + 2].eq_ignore_ascii_case(&b'n')
        {
            let start = index + 3;
            let mut end = start;
            while end < bytes.len() && !matches!(bytes[end], b'\\' | b'}' | b'\n') {
                end += 1;
            }
            insert_family(families, &String::from_utf8_lossy(&bytes[start..end]));
            index = end;
        } else {
            index += 1;
        }
    }
}
