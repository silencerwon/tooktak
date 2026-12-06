use std::collections::BTreeMap;

use super::*;

fn local(path: &str, hash: &str) -> LocalFile {
    LocalFile {
        path: path.into(),
        hash: hash.into(),
    }
}

fn remote(path: &str, hash: &str) -> RemoteFile {
    remote_made(path, hash, &format!("id-{path}"), "2026-12-07T00:00:00Z")
}

fn remote_made(path: &str, hash: &str, id: &str, created: &str) -> RemoteFile {
    RemoteFile {
        path: path.into(),
        id: id.into(),
        hash: hash.into(),
        created: created.into(),
    }
}

fn base(entries: &[(&str, &str)]) -> BTreeMap<String, Base> {
    entries
        .iter()
        .map(|(path, hash)| {
            (
                path.to_string(),
                Base {
                    id: format!("id-{path}"),
                    hash: hash.to_string(),
                },
            )
        })
        .collect()
}

const P: &str = "tasks/0001-a.md";

fn one(l: Option<&str>, r: Option<&str>, b: Option<&str>) -> Vec<Action> {
    let locals: Vec<LocalFile> = l.map(|hash| local(P, hash)).into_iter().collect();
    let remotes: Vec<RemoteFile> = r.map(|hash| remote(P, hash)).into_iter().collect();
    let bases = b.map(|hash| base(&[(P, hash)])).unwrap_or_default();
    let plan = plan(&locals, &remotes, &bases);
    assert!(plan.after_reconcile.is_empty());
    plan.actions
}

fn replace(hash: &str) -> Option<Base> {
    Some(Base {
        id: format!("id-{P}"),
        hash: hash.into(),
    })
}

#[test]
fn every_row_of_the_table() {
    let id = format!("id-{P}");
    let p = || P.to_string();
    let download = |hash: &str| Action::Download {
        path: p(),
        id: id.clone(),
        hash: hash.into(),
    };
    let keep = |hash: &str| Action::KeepBoth {
        path: p(),
        id: id.clone(),
        hash: hash.into(),
        side: format!("tasks/0001-a.sync-{hash}.md"),
    };
    type Case<'a> = (
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Vec<Action>,
    );
    let cases: Vec<Case> = vec![
        (
            "same on both sides",
            Some("x"),
            Some("x"),
            Some("x"),
            vec![],
        ),
        (
            "local changed",
            Some("y"),
            Some("x"),
            Some("x"),
            vec![Action::Upload {
                path: p(),
                replace: replace("x"),
            }],
        ),
        (
            "remote changed",
            Some("x"),
            Some("y"),
            Some("x"),
            vec![download("y")],
        ),
        (
            "both changed",
            Some("y"),
            Some("z"),
            Some("x"),
            vec![keep("z")],
        ),
        (
            "both changed to the same",
            Some("y"),
            Some("y"),
            Some("x"),
            vec![Action::Adopt {
                path: p(),
                id: id.clone(),
                hash: "y".into(),
            }],
        ),
        (
            "only local, never synchronized",
            Some("x"),
            None,
            None,
            vec![Action::Upload {
                path: p(),
                replace: None,
            }],
        ),
        (
            "only remote, never synchronized",
            None,
            Some("x"),
            None,
            vec![download("x")],
        ),
        (
            "deleted locally",
            None,
            Some("x"),
            Some("x"),
            vec![Action::RemoveRemote {
                path: p(),
                id: id.clone(),
            }],
        ),
        (
            "deleted remotely",
            Some("x"),
            None,
            Some("x"),
            vec![Action::RemoveLocal { path: p() }],
        ),
        (
            "deleted locally, changed remotely",
            None,
            Some("y"),
            Some("x"),
            vec![download("y")],
        ),
        (
            "deleted remotely, changed locally",
            Some("y"),
            None,
            Some("x"),
            vec![Action::Upload {
                path: p(),
                replace: None,
            }],
        ),
        (
            "deleted on both sides",
            None,
            None,
            Some("x"),
            vec![Action::Forget { path: p() }],
        ),
        // FR-051: without a record, different content on both sides stays on both sides.
        (
            "no record, different content",
            Some("x"),
            Some("y"),
            None,
            vec![keep("y")],
        ),
        (
            "no record, same content",
            Some("x"),
            Some("x"),
            None,
            vec![Action::Adopt {
                path: p(),
                id: id.clone(),
                hash: "x".into(),
            }],
        ),
    ];
    for (name, l, r, b, expected) in cases {
        assert_eq!(one(l, r, b), expected, "{name}");
    }
}

#[test]
fn only_the_four_folders_without_dot_names_are_synchronized() {
    for path in [
        "tasks/a.md",
        "attachments/0001-ab12cd34/x.png",
        "trash/tasks/a.md",
        "conflicts/u/a.md",
    ] {
        assert!(in_scope(path), "{path}");
    }
    for path in [
        "README.md",
        ".tooktak/x",
        "tasks/.tooktak-ab12",
        "tasks",
        "attachments/.DS_Store",
        "other/a.md",
        "tasks/.hidden/a.md",
    ] {
        assert!(!in_scope(path), "{path}");
    }
    let plan = plan(
        &[local("notes.md", "x"), local("tasks/.tmp", "x")],
        &[remote("elsewhere/a.md", "x")],
        &base(&[("notes.md", "x")]),
    );
    assert_eq!(plan, Plan::default());
}

#[test]
fn the_side_name_keeps_the_extension() {
    assert_eq!(
        side_path("tasks/0001-a.md", "0123456789abcdef"),
        "tasks/0001-a.sync-01234567.md"
    );
    assert_eq!(
        side_path("attachments/0001/source", "abc"),
        "attachments/0001/source.sync-abc"
    );
    assert_eq!(
        side_path("attachments/0001/a.tar.gz", "12345678"),
        "attachments/0001/a.tar.sync-12345678.gz"
    );
}

#[test]
fn transfers_go_by_folder_and_removals_come_last() {
    let plan = plan(
        &[
            local("conflicts/u/c.md", "1"),
            local("trash/tasks/t.md", "1"),
            local("tasks/b.md", "1"),
            local("tasks/gone.md", "1"),
            local("attachments/0001/x.png", "1"),
        ],
        &[
            remote("tasks/a.md", "2"),
            remote("attachments/0002/old.png", "3"),
        ],
        &base(&[("tasks/gone.md", "1"), ("attachments/0002/old.png", "3")]),
    );
    let order: Vec<&str> = plan.actions.iter().map(Action::sort_path).collect();
    assert_eq!(
        order,
        [
            "attachments/0001/x.png",
            "tasks/a.md",
            "tasks/b.md",
            "trash/tasks/t.md",
            "conflicts/u/c.md",
            "attachments/0002/old.png",
            "tasks/gone.md",
        ]
    );
    assert!(matches!(plan.actions[5], Action::RemoveRemote { .. }));
    assert!(matches!(plan.actions[6], Action::RemoveLocal { .. }));
}

#[test]
fn the_earliest_remote_file_of_a_name_is_the_file() {
    let remotes = [
        remote_made(P, "late", "id-2", "2026-12-07T00:00:02Z"),
        remote_made(P, "early", "id-1", "2026-12-07T00:00:01Z"),
        remote_made(P, "early", "id-3", "2026-12-07T00:00:03Z"),
    ];
    let plan = plan(&[], &remotes, &BTreeMap::new());
    assert_eq!(
        plan.actions,
        [
            Action::Download {
                path: P.into(),
                id: "id-1".into(),
                hash: "early".into()
            },
            Action::SideCopy {
                side: "tasks/0001-a.sync-late.md".into(),
                id: "id-2".into(),
                hash: "late".into()
            },
        ]
    );
    // The copy with the same content needs no download; both extras leave the remote folder.
    assert_eq!(
        plan.after_reconcile,
        [
            Action::RemoveRemote {
                path: P.into(),
                id: "id-2".into()
            },
            Action::RemoveRemote {
                path: P.into(),
                id: "id-3".into()
            },
        ]
    );
}

#[test]
fn a_duplicate_that_is_already_beside_the_file_is_not_fetched_again() {
    let remotes = [
        remote_made(P, "early", "id-1", "2026-12-07T00:00:01Z"),
        remote_made(P, "late", "id-2", "2026-12-07T00:00:02Z"),
    ];
    let locals = [
        local(P, "early"),
        local("tasks/0001-a.sync-late.md", "late"),
    ];
    let plan = plan(&locals, &remotes, &BTreeMap::new());
    assert!(
        !plan
            .actions
            .iter()
            .any(|action| matches!(action, Action::SideCopy { .. }))
    );
    assert_eq!(plan.after_reconcile.len(), 1);
}
