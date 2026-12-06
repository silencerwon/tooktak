use serde_json::json;

use super::*;

fn entry(id: &str, name: &str, parent: &str, folder: bool, created: &str) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        parent: Some(parent.into()),
        folder,
        hash: (!folder).then(|| format!("hash-{id}")),
        created: created.into(),
    }
}

#[test]
fn paths_follow_the_parent_folders_up_to_the_root() {
    let items = [
        entry("d1", "tasks", "root", true, "1"),
        entry("d2", "attachments", "root", true, "1"),
        entry("d3", "0001-ab12cd34", "d2", true, "1"),
        entry("f1", "0001-a.md", "d1", false, "2"),
        entry("f2", "shot.png", "d3", false, "2"),
        // Another folder of this app, and a file whose folder is not listed.
        entry("d9", "tasks", "other-root", true, "1"),
        entry("f8", "x.md", "d9", false, "2"),
        entry("f9", "y.md", "unknown", false, "2"),
    ];
    let (files, folders) = paths("root", &items);
    let listed: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, item)| (path.as_str(), item.id.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            ("tasks/0001-a.md", "f1"),
            ("attachments/0001-ab12cd34/shot.png", "f2")
        ]
    );
    assert_eq!(
        folders.get("attachments/0001-ab12cd34").map(String::as_str),
        Some("d3")
    );
    assert_eq!(folders.len(), 3);
}

#[test]
fn of_two_folders_with_one_name_the_earliest_is_used_and_both_are_read() {
    let items = [
        entry("late", "tasks", "root", true, "2026-12-07T10:00:00Z"),
        entry("early", "tasks", "root", true, "2026-12-07T09:00:00Z"),
        entry("f1", "a.md", "late", false, "3"),
        entry("f2", "b.md", "early", false, "3"),
    ];
    let (files, folders) = paths("root", &items);
    assert_eq!(folders["tasks"], "early");
    assert_eq!(files.len(), 2);
}

#[test]
fn a_listing_entry_is_read_and_google_documents_are_skipped() {
    let file = json!({ "id": "f1", "name": "a.md", "parents": ["d1"], "mimeType": "text/markdown",
        "sha256Checksum": "abc", "createdTime": "2026-12-07T09:00:00.000Z" });
    let read = item(&file).unwrap();
    assert_eq!(
        (read.parent.as_deref(), read.hash.as_deref(), read.folder),
        (Some("d1"), Some("abc"), false)
    );
    let folder = json!({ "id": "d1", "name": "tasks", "mimeType": FOLDER });
    assert!(item(&folder).unwrap().folder);
    let document =
        json!({ "id": "g1", "name": "문서", "mimeType": "application/vnd.google-apps.document" });
    assert!(item(&document).is_none());
}

#[test]
fn the_upload_body_holds_the_metadata_and_the_content() {
    let body = multipart(&json!({ "name": "a.md" }), b"content", "B");
    let text = String::from_utf8(body).unwrap();
    assert_eq!(
        text,
        "--B\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{\"name\":\"a.md\"}\r\n--B\r\nContent-Type: application/octet-stream\r\n\r\ncontent\r\n--B--\r\n"
    );
}

#[test]
fn folders_of_the_drive_desktop_app_are_recognized() {
    use std::path::Path;
    for path in [
        "/Users/me/Library/CloudStorage/GoogleDrive-me@example.com/My Drive/tooktak",
        "/Users/me/Google Drive/tooktak",
        "/Volumes/GoogleDrive/My Drive/tooktak",
    ] {
        assert!(in_drive_app_folder(Path::new(path)), "{path}");
    }
    for path in [
        "/Users/me/tooktak",
        "/Users/me/Library/CloudStorage/Dropbox/tooktak",
        "/Users/me/Google Drive Notes/x",
    ] {
        assert!(!in_drive_app_folder(Path::new(path)), "{path}");
    }
}
