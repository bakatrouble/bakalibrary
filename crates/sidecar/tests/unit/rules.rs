//! The four association rules and the orphan cases.

use bakalibrary_scan::FolderClass;
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{OrphanReason, Rule, associate};

use crate::support::{Scratch, file, link, plain, release};

#[test]
fn the_longest_video_stem_wins() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 1.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 10.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Show/Show - 10.rus.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Show/Show - 10.rus.srt");
    assert_eq!(link.video, "Show/Show - 10.mkv");
    assert_eq!(link.rule, Rule::StemPrefix);
}

#[test]
fn a_stem_prefix_must_end_at_a_word_boundary() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Movie/MovieNight.rus.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    // The release has one video, so rule 4 still claims the file.
    let link = link(&association, "Movie/MovieNight.rus.srt");
    assert_eq!(link.rule, Rule::SingleVideo);
    assert_eq!(link.title.as_deref(), Some("MovieNight"));
}

#[test]
fn a_concatenated_suffix_leaves_the_video_stem() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/MovieRUS.srt", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/MovieRUS.srt");
    assert_eq!(link.rule, Rule::SameStem);
    assert_eq!(link.language.as_deref(), Some("rus"));
    assert_eq!(link.name, "Movie.rus.srt");
}

#[test]
fn the_same_stem_rule_reaches_into_a_subfolder() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Movie/Subs/Movie~RUS.srt",
                FileRole::Subtitle,
                FolderClass::Sidecar,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/Subs/Movie~RUS.srt");
    assert_eq!(link.rule, Rule::SameStem);
    assert_eq!(link.video, "Movie/Movie.mkv");
    assert_eq!(link.language.as_deref(), Some("rus"));
}

#[test]
fn the_episode_key_links_names_that_do_not_share_a_stem() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show S01E01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show S01E02.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Show/RUS/Show 1x02.srt",
                FileRole::Subtitle,
                FolderClass::Sidecar,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Show/RUS/Show 1x02.srt");
    assert_eq!(link.video, "Show/Show S01E02.mkv");
    assert_eq!(link.rule, Rule::EpisodeKey);
    assert_eq!(link.language.as_deref(), Some("rus"));
    assert_eq!(link.title, None, "the show name is not a track title");
    assert_eq!(link.name, "Show S01E02.rus.srt");
}

#[test]
fn the_episode_key_must_name_exactly_one_video() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show S01E01.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Show/Show S01E01 v2.mkv",
                FileRole::Video,
                FolderClass::Main,
            ),
            file(
                "Show/Show 1x01.rus.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert!(association.links.is_empty());
    assert_eq!(association.orphans.len(), 1);
    assert_eq!(association.orphans[0].reason, OrphanReason::Unmatched);
}

#[test]
fn a_single_video_claims_sidecars_with_another_name() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Movie/RUS Sound/Track 02.srt",
                FileRole::Subtitle,
                FolderClass::Sidecar,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/RUS Sound/Track 02.srt");
    assert_eq!(link.rule, Rule::SingleVideo);
    assert_eq!(link.title.as_deref(), Some("Track"));
    assert_eq!(link.language.as_deref(), Some("rus"));
    assert_eq!(link.name, "Movie.Track.rus.srt");
}

#[test]
fn a_single_video_does_not_claim_extra_folders() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Movie/Bonus/Track 02.rus.srt",
                FileRole::Subtitle,
                FolderClass::Extra,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert!(association.links.is_empty());
    assert_eq!(association.orphans[0].reason, OrphanReason::ExtraFolder);
}

#[test]
fn a_release_without_a_video_has_only_orphans() {
    let scratch = Scratch::new();
    let release = release(
        "Subs",
        vec![
            file(
                "Subs/Show - 01.rus.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
            file(
                "Subs/Show - 02.rus.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert!(association.links.is_empty());
    assert_eq!(association.orphans.len(), 2);
    assert!(
        association
            .orphans
            .iter()
            .all(|orphan| orphan.reason == OrphanReason::NoVideo)
    );
}

#[test]
fn extra_videos_are_not_counted_as_the_single_video() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 02.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Show/NC/Show - NCOP.mkv",
                FileRole::Extra,
                FolderClass::Extra,
            ),
            file(
                "Show/NC/Show - NCOP.rus.srt",
                FileRole::Subtitle,
                FolderClass::Extra,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert!(association.links.is_empty());
    assert_eq!(association.orphans[0].reason, OrphanReason::Unmatched);
}

#[test]
fn folders_are_only_looked_at_inside_the_release() {
    let scratch = Scratch::new();
    let release = release(
        "Show - 01",
        vec![
            file(
                "Show - 01/Show - 01.mkv",
                FileRole::Video,
                FolderClass::Main,
            ),
            file(
                "Show - 01/Show - 01.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Show - 01/Show - 01.srt");
    assert_eq!(
        link.language, None,
        "the release name is not a sidecar folder"
    );
}
