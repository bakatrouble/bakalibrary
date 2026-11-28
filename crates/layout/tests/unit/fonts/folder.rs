//! The global folder: how releases register, share and release entries.

use std::collections::BTreeSet;

use bakalibrary_layout::fonts::{FONT_FOLDER, FontFolder, FontProblem, WARNING_BYTES};
use bakalibrary_schema::{DesiredContent, DesiredEntry};

use super::support::{CENTURY, COLLECTION, LUCIDA, ReleaseTree, ass};

fn hash8(bytes: &[u8]) -> String {
    let hash = blake3::hash(bytes).to_hex().to_string();
    hash[..8].to_owned()
}

fn link_target(entry: &DesiredEntry) -> &str {
    match &entry.content {
        DesiredContent::Symlink { target } => target,
        other => panic!("{} is {other:?}, not a symlink", entry.path),
    }
}

#[test]
fn a_referenced_font_is_linked_by_family_style_and_hash() {
    let tree = ReleaseTree::new(
        "Anime/Release A",
        &[
            ("fonts/CenturyGothic.ttf", CENTURY),
            ("RUS Subs/rus.ass", ass(&["Century Gothic"]).as_bytes()),
        ],
    );
    let mut folder = FontFolder::new(true);

    let scan = folder.register("Anime/Release A", &tree.files());

    assert_eq!(scan.linked, 1);
    assert_eq!(scan.skipped, 0);
    assert!(!scan.has_issues());
    let links = folder.links();
    let name = format!("Century Gothic-Regular-{}.ttf", hash8(CENTURY));
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].name, name);
    assert_eq!(
        links[0].target,
        tree.path("fonts/CenturyGothic.ttf")
            .to_string_lossy()
            .into_owned()
    );
    assert_eq!(links[0].size, u64::try_from(CENTURY.len()).unwrap());

    let entries = folder.desired();
    assert_eq!(entries[0], DesiredEntry::directory(FONT_FOLDER));
    assert_eq!(entries[1].path, format!("{FONT_FOLDER}/{name}"));
    assert_eq!(
        link_target(&entries[1]),
        tree.path("fonts/CenturyGothic.ttf")
            .to_string_lossy()
            .into_owned()
    );
}

#[test]
fn only_referenced_keeps_the_fonts_the_subtitles_name() {
    let tree = ReleaseTree::new(
        "Anime/Release A",
        &[
            ("fonts/CenturyGothic.ttf", CENTURY),
            ("fonts/LucidaSans.ttf", LUCIDA),
            ("Subs/rus.ass", ass(&["@CENTURY GOTHIC"]).as_bytes()),
        ],
    );

    let mut referenced = FontFolder::new(true);
    let scan = referenced.register("Anime/Release A", &tree.files());
    assert_eq!(scan.linked, 1);
    assert_eq!(scan.skipped, 1);
    assert_eq!(referenced.links().len(), 1);
    assert!(
        referenced.links()[0]
            .name
            .starts_with("Century Gothic-Regular-")
    );

    let mut all = FontFolder::new(false);
    let scan = all.register("Anime/Release A", &tree.files());
    assert_eq!(scan.linked, 2);
    assert_eq!(scan.skipped, 0);
    let names: Vec<String> = all.links().into_iter().map(|link| link.name).collect();
    assert_eq!(names.len(), 2);
    assert!(names[0].starts_with("Century Gothic-"));
    assert!(names[1].starts_with("Lucida Sans-"));
}

#[test]
fn identical_files_from_two_releases_share_one_entry_until_the_last_goes() {
    let first = ReleaseTree::new("Anime/Release A", &[("fonts/a.ttf", CENTURY)]);
    let second = ReleaseTree::new("Anime/Release B", &[("Fonts/b.ttf", CENTURY)]);
    let mut folder = FontFolder::new(false);

    folder.register("Anime/Release A", &first.files());
    folder.register("Anime/Release B", &second.files());

    let links = folder.links();
    assert_eq!(links.len(), 1);
    let releases: BTreeSet<String> = ["Anime/Release A", "Anime/Release B"]
        .map(str::to_owned)
        .into_iter()
        .collect();
    assert_eq!(links[0].releases, releases);
    assert_eq!(
        links[0].target,
        first.path("fonts/a.ttf").to_string_lossy().into_owned()
    );

    assert_eq!(folder.unregister("Anime/Release A"), 0);
    let links = folder.links();
    assert_eq!(links.len(), 1);
    assert_eq!(
        links[0].releases,
        ["Anime/Release B".to_owned()].into_iter().collect()
    );
    assert_eq!(
        links[0].target,
        second.path("Fonts/b.ttf").to_string_lossy().into_owned()
    );

    assert_eq!(folder.unregister("Anime/Release B"), 1);
    assert!(folder.links().is_empty());
    assert_eq!(folder.desired(), vec![DesiredEntry::directory(FONT_FOLDER)]);
}

#[test]
fn registering_a_release_again_replaces_its_previous_fonts() {
    let first = ReleaseTree::new("Anime/Release A", &[("fonts/a.ttf", CENTURY)]);
    let mut folder = FontFolder::new(false);
    folder.register("Anime/Release A", &first.files());
    assert_eq!(folder.links().len(), 1);

    let second = ReleaseTree::new("Anime/Release A", &[("fonts/b.ttf", LUCIDA)]);
    folder.register("Anime/Release A", &second.files());

    let links = folder.links();
    assert_eq!(links.len(), 1);
    assert!(links[0].name.starts_with("Lucida Sans-"));
    assert_eq!(
        links[0].target,
        second.path("fonts/b.ttf").to_string_lossy().into_owned()
    );
}

#[test]
fn two_copies_inside_one_release_are_one_reference() {
    let tree = ReleaseTree::new(
        "Anime/Release A",
        &[
            ("fonts/one.ttf", CENTURY),
            ("RUS Subs/fonts/two.ttf", CENTURY),
        ],
    );
    let mut folder = FontFolder::new(false);

    folder.register("Anime/Release A", &tree.files());

    let links = folder.links();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].releases.len(), 1);
}

#[test]
fn a_collection_is_linked_whole_and_named_after_its_first_face() {
    let tree = ReleaseTree::new(
        "Anime/Release A",
        &[
            ("fonts/Fallback.ttc", COLLECTION),
            ("Subs/rus.ass", ass(&["Collection First"]).as_bytes()),
        ],
    );
    let mut folder = FontFolder::new(true);

    let scan = folder.register("Anime/Release A", &tree.files());

    assert_eq!(scan.linked, 1);
    let links = folder.links();
    assert_eq!(
        links[0].name,
        format!("Collection First-Regular-{}.ttc", hash8(COLLECTION))
    );
    assert_eq!(
        links[0].target,
        tree.path("fonts/Fallback.ttc")
            .to_string_lossy()
            .into_owned()
    );
}

#[test]
fn unreadable_and_malformed_fonts_are_reported_and_the_rest_still_link() {
    let tree = ReleaseTree::new(
        "Anime/Release A",
        &[
            ("fonts/broken.ttf", b"this is not a font"),
            ("fonts/gone.ttf", CENTURY),
            ("fonts/CenturyGothic.ttf", CENTURY),
        ],
    );
    tree.remove("fonts/gone.ttf");
    let mut folder = FontFolder::new(false);

    let scan = folder.register("Anime/Release A", &tree.files());

    assert_eq!(scan.linked, 1);
    assert_eq!(scan.issues.len(), 2);
    assert!(scan.has_issues());
    assert!(
        scan.issues
            .iter()
            .any(|issue| matches!(issue.problem, FontProblem::Malformed(_)))
    );
    assert!(
        scan.issues
            .iter()
            .any(|issue| matches!(issue.problem, FontProblem::Unreadable(_)))
    );
    assert_eq!(folder.links().len(), 1);
}

#[test]
fn the_size_warning_starts_at_one_hundred_mebibytes() {
    let tree = ReleaseTree::new("Anime/Release A", &[("fonts/CenturyGothic.ttf", CENTURY)]);
    let mut folder = FontFolder::new(false);
    folder.register("Anime/Release A", &tree.files());

    assert_eq!(WARNING_BYTES, 100 * 1024 * 1024);
    assert_eq!(folder.total_bytes(), u64::try_from(CENTURY.len()).unwrap());
    assert!(folder.warning(WARNING_BYTES).is_none());

    let warning = folder.warning(0).expect("the folder is over zero bytes");
    assert!(warning.contains(FONT_FOLDER), "{warning}");
    assert!(warning.contains("1 files"), "{warning}");
    assert!(warning.contains("MiB"), "{warning}");
}
