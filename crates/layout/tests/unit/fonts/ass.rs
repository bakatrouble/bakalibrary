//! `Style:` lines, `Format:` field order and `\fn` tags.

use std::collections::BTreeSet;

use bakalibrary_layout::fonts::ass::{normalize_family, referenced_families};

fn families(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn style_fontnames_and_fn_tags_are_collected() {
    let text = "\
[Script Info]
ScriptType: v4.00+

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour
Style: Default,Century Gothic,20,&H00FFFFFF
Style: Sign,@Lucida Sans,18,&H00FFFFFF

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,0:00:02.00,Default,,0,0,0,,{\\fnComic Sans MS\\b1}Hello
Dialogue: 0,0:00:02.00,0:00:04.00,Default,,0,0,0,,{\\i1}Plain text
";
    assert_eq!(
        referenced_families(text),
        families(&["century gothic", "lucida sans", "comic sans ms"])
    );
}

#[test]
fn the_format_line_decides_which_field_is_the_fontname() {
    let text = "\
[V4+ Styles]
Format: Name, Fontsize, Fontname, PrimaryColour
Style: Default,20,Comic Sans MS,&H00FFFFFF
";
    assert_eq!(referenced_families(text), families(&["comic sans ms"]));
}

#[test]
fn a_fn_tag_stops_at_the_next_tag_or_brace() {
    let text = "\
[Events]
Dialogue: 0,0:00:00.00,0:00:02.00,Default,,0,0,0,,{\\fnCentury Gothic\\fs24}One {\\fn@Lucida Sans}Two{\\fn}Three
";
    assert_eq!(
        referenced_families(text),
        families(&["century gothic", "lucida sans"])
    );
}

#[test]
fn style_lines_outside_a_styles_section_are_not_fonts() {
    let text = "\
[Script Info]
Style: NotAFont,20

[Events]
Style: AlsoNotAFont,20
Dialogue: 0,0:00:00.00,0:00:02.00,Default,,0,0,0,,Plain
";
    assert!(referenced_families(text).is_empty());
}

#[test]
fn ssa_and_ass_style_sections_are_read() {
    let text = "\
[V4 Styles]
Format: Name, Fontname, Fontsize
Style: Default,Century Gothic,20
";
    assert_eq!(referenced_families(text), families(&["century gothic"]));
}

#[test]
fn family_names_are_trimmed_folded_and_stripped_of_at() {
    assert_eq!(normalize_family("  @Century   Gothic "), "century gothic");
    assert_eq!(normalize_family(""), "");
}
