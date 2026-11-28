//! Size, mtime and inode snapshots.

use std::fs;

use bakalibrary_scan::Snapshot;
use time::{Duration, OffsetDateTime};

use crate::support::scratch;

fn find_rel(scan: &bakalibrary_scan::SourceScan, rel_path: &str) -> Snapshot {
    scan.releases
        .iter()
        .flat_map(|release| release.files.iter())
        .chain(scan.loose.iter())
        .find(|file| file.rel_path == rel_path)
        .unwrap_or_else(|| panic!("{rel_path}"))
        .snapshot
}

#[test]
fn a_snapshot_records_size_mtime_and_inode() {
    let scratch = scratch();
    let path = scratch.touch("Show/Show - 01.mkv");
    fs::write(&path, b"twelve bytes").expect("write file");
    let scan = scratch.scan();
    let snapshot = find_rel(&scan, "Show/Show - 01.mkv");
    assert_eq!(snapshot.size, 12);
    assert!(snapshot.inode > 0, "inode is read on unix");
    let age = OffsetDateTime::now_utc() - snapshot.mtime;
    assert!(age < Duration::minutes(5), "mtime is the file's own: {age}");
}

#[test]
fn two_files_have_different_inodes() {
    use std::os::unix::fs::MetadataExt;

    let scratch = scratch();
    scratch.touch("Show/a.mkv");
    scratch.touch("Show/b.mkv");
    let scan = scratch.scan();
    let first = find_rel(&scan, "Show/a.mkv");
    let second = find_rel(&scan, "Show/b.mkv");
    assert_ne!(first.inode, second.inode);
    let metadata = fs::metadata(scratch.path.join("Show/a.mkv")).expect("metadata");
    assert_eq!(first.inode, metadata.ino());
}

#[test]
fn changed_reports_size_and_mtime_but_not_inode() {
    let base = Snapshot {
        size: 10,
        mtime: OffsetDateTime::UNIX_EPOCH,
        inode: 7,
    };
    let grown = Snapshot { size: 11, ..base };
    let touched = Snapshot {
        mtime: OffsetDateTime::UNIX_EPOCH + Duration::seconds(5),
        ..base
    };
    let replaced = Snapshot { inode: 8, ..base };
    assert!(!base.changed(&base));
    assert!(base.changed(&grown));
    assert!(base.changed(&touched));
    assert!(!base.changed(&replaced));
    assert!(!base.replaced(&base));
    assert!(base.replaced(&replaced));
    assert!(!base.replaced(&grown));
}
