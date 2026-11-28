//! Flattening AniList's markdown for `<plot>`.

use bakalibrary_layout::text::plain;

#[test]
fn breaks_become_newlines_and_other_tags_disappear() {
    let value = "First line.<br><br>\r\nSecond <i>emphasised</i> line.<br/>Third.";
    assert_eq!(
        plain(value),
        "First line.\n\nSecond emphasised line.\nThird."
    );
}

#[test]
fn entities_are_decoded_once() {
    assert_eq!(
        plain("Tom &amp; Jerry &lt;3 &quot;quoted&quot; &#39;single&#39; &nbsp;end"),
        "Tom & Jerry <3 \"quoted\" 'single' end"
    );
    assert_eq!(
        plain("unknown &notanentity; stays"),
        "unknown &notanentity; stays"
    );
}

#[test]
fn plain_text_passes_through_with_trimmed_blank_lines() {
    assert_eq!(plain("  A normal overview.  \n\n"), "A normal overview.");
    assert_eq!(plain("Line one\n\n\n\nLine two"), "Line one\n\nLine two");
}
