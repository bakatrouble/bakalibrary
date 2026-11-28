//! Turning a provider's rich text into the plain text an NFO carries.
//!
//! AniList descriptions are markdown written by editors, so they arrive with
//! `<br>` line breaks (often followed by a Windows `\r\n`) and occasional
//! `<i>` emphasis. Jellyfin shows `<plot>` as plain text, so tags are removed,
//! the few entities AniList emits are decoded, and runs of blank lines
//! collapse to one empty line. TMDB overviews are already plain text and pass
//! through unchanged.

/// Flatten provider rich text for `<plot>`.
#[must_use]
pub fn plain(value: &str) -> String {
    let mut text = strip_tags(value);
    text = decode_entities(&text);
    let normalised = text.replace("\r\n", "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in normalised.split('\n') {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() && lines.last().is_none_or(String::is_empty) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

/// Remove every tag, turning a break into a newline and the rest into
/// nothing.
fn strip_tags(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>').map(|end| start + end) else {
            out.push_str(&rest[start..]);
            return out;
        };
        let tag = &rest[start + 1..end];
        if tag
            .trim_start_matches('/')
            .trim_end_matches('/')
            .trim()
            .eq_ignore_ascii_case("br")
        {
            out.push('\n');
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn decode_entities(value: &str) -> String {
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        let Some(end) = rest[start..].find(';').map(|end| start + end) else {
            decoded.push_str(&rest[start..]);
            return decoded;
        };
        let entity = &rest[start..=end];
        let replacement = match entity {
            "&amp;" => Some("&"),
            "&lt;" => Some("<"),
            "&gt;" => Some(">"),
            "&quot;" => Some("\""),
            "&#39;" | "&apos;" => Some("'"),
            "&nbsp;" => Some(" "),
            "&mdash;" => Some("—"),
            "&ndash;" => Some("–"),
            "&hellip;" => Some("…"),
            _ => None,
        };
        match replacement {
            Some(text) => decoded.push_str(text),
            None => decoded.push_str(entity),
        }
        rest = &rest[end + 1..];
    }
    decoded.push_str(rest);
    decoded
}
