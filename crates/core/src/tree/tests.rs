#![allow(clippy::unwrap_used)]

use super::*;
use crate::task::Content;

const TASK: &str =
    r#"{ "kelve": "task/1", "title": "T", "situation": "S.", "flow": ["say: Done."] }"#;

/// kelve's own tasks: two in Start here, one in Bigger changes/Helpers.
fn content() -> Content {
    let files: Vec<(&str, &[u8])> = vec![
        (
            "sandbox.json",
            br#"["Start here/one.json", "Start here/two.json", "Bigger changes/Helpers/three.json"]"#,
        ),
        ("tasks/Start here/one.json", TASK.as_bytes()),
        ("tasks/Start here/two.json", TASK.as_bytes()),
        ("tasks/Bigger changes/Helpers/three.json", TASK.as_bytes()),
    ];
    Content::from_files(files).unwrap()
}

/// The tree as the store would make it from what's added.
fn made(content: &Content, mut nodes: Vec<Node>) -> Vec<Node> {
    let mut folders: BTreeMap<String, i64> = nodes
        .iter()
        .filter_map(|n| Some((n.builtin.clone()?, n.id)))
        .collect();
    for add in to_add(&nodes, content) {
        let id = nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let (parent, name, task, builtin) = match add {
            Add::Folder { path, parent, name } => {
                folders.insert(path.clone(), id);
                (
                    parent.and_then(|p| folders.get(&p).copied()),
                    name,
                    None,
                    Some(path),
                )
            }
            Add::Task { task, folder, name } => {
                (folders.get(&folder).copied(), name, Some(task), None)
            }
        };
        let place = next_place(&nodes, parent);
        nodes.push(Node {
            id,
            parent,
            place,
            name,
            task,
            builtin,
        });
    }
    nodes
}

/// The tree as lines, a folder's things indented under it.
fn lines(nodes: &[Node]) -> Vec<String> {
    fn walk(s: &[Shown], depth: usize, out: &mut Vec<String>) {
        for n in s {
            out.push(format!("{}{}", "  ".repeat(depth), n.name));
            walk(&n.kids, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(&shown(nodes, &|id| Some(id.to_string())), 0, &mut out);
    out
}

fn apply(nodes: &mut [Node], changes: &[(i64, Option<i64>, i64)]) {
    for (id, parent, place) in changes {
        let n = nodes.iter_mut().find(|n| n.id == *id).unwrap();
        n.parent = *parent;
        n.place = *place;
    }
}

fn own_task(id: i64, parent: Option<i64>, place: i64, name: &str) -> Node {
    Node {
        id,
        parent,
        place,
        name: name.into(),
        task: Some(format!("own-{id}")),
        builtin: None,
    }
}

#[test]
fn kelves_own_tasks_start_in_their_folders_in_order() {
    let c = content();
    let nodes = made(&c, Vec::new());
    assert_eq!(
        lines(&nodes),
        [
            "Start here",
            "  one",
            "  two",
            "Bigger changes",
            "  Helpers",
            "    three"
        ]
    );
    // Again, and nothing's added.
    assert!(to_add(&nodes, &c).is_empty());
}

#[test]
fn a_task_kelve_gains_goes_where_its_folder_is_and_one_moved_stays() {
    let c = content();
    let mut nodes = made(&c, Vec::new());
    // The person renames Start here, moves one to the top, and takes two
    // out of the tree (as if it were new to them).
    nodes[0].name = "First".into();
    let one = nodes
        .iter()
        .find(|n| n.task.as_deref() == Some("one"))
        .unwrap()
        .id;
    let changes = moved(&nodes, one, None, Where::Into).unwrap();
    apply(&mut nodes, &changes);
    nodes.retain(|n| n.task.as_deref() != Some("two"));
    let nodes = made(&c, nodes);
    assert_eq!(
        lines(&nodes),
        [
            "First",
            "  two",
            "Bigger changes",
            "  Helpers",
            "    three",
            "one"
        ]
    );
}

#[test]
fn what_kelve_no_longer_has_goes() {
    let c = content();
    let mut nodes = made(&c, Vec::new());
    nodes.push(own_task(50, None, 9, "mine"));
    nodes.push(own_task(51, None, 10, "lost"));
    nodes.push(Node {
        id: 52,
        parent: None,
        place: 11,
        name: "old".into(),
        task: Some("a-task-kelve-dropped".into()),
        builtin: None,
    });
    let own: BTreeSet<String> = ["own-50".to_string()].into();
    assert_eq!(gone(&nodes, &c, &own), [51, 52]);
}

#[test]
fn things_move_into_folders_before_and_after_others_and_to_the_top() {
    let c = content();
    let mut nodes = made(&c, Vec::new());
    let id = |nodes: &[Node], name: &str| nodes.iter().find(|n| n.name == name).unwrap().id;
    // two before one.
    let changes = moved(
        &nodes,
        id(&nodes, "two"),
        Some(id(&nodes, "one")),
        Where::Before,
    )
    .unwrap();
    apply(&mut nodes, &changes);
    assert_eq!(lines(&nodes)[..3], ["Start here", "  two", "  one"]);
    // Helpers after Start here, at the top.
    let changes = moved(
        &nodes,
        id(&nodes, "Helpers"),
        Some(id(&nodes, "Start here")),
        Where::After,
    )
    .unwrap();
    apply(&mut nodes, &changes);
    assert_eq!(
        lines(&nodes),
        [
            "Start here",
            "  two",
            "  one",
            "Helpers",
            "  three",
            "Bigger changes"
        ]
    );
    // one into Helpers, last.
    let changes = moved(
        &nodes,
        id(&nodes, "one"),
        Some(id(&nodes, "Helpers")),
        Where::Into,
    )
    .unwrap();
    apply(&mut nodes, &changes);
    assert_eq!(
        lines(&nodes),
        [
            "Start here",
            "  two",
            "Helpers",
            "  three",
            "  one",
            "Bigger changes"
        ]
    );
    // Not into itself, nor into what's in it, nor into a task.
    let helpers = id(&nodes, "Helpers");
    assert!(moved(&nodes, helpers, Some(helpers), Where::Into).is_err());
    nodes.push(Node {
        id: 90,
        parent: Some(helpers),
        place: 9,
        name: "deeper".into(),
        task: None,
        builtin: None,
    });
    assert!(
        moved(&nodes, helpers, Some(90), Where::Into)
            .unwrap_err()
            .contains("inside itself")
    );
    assert!(moved(&nodes, helpers, Some(id(&nodes, "two")), Where::Into).is_err());
    assert!(moved(&nodes, 999, None, Where::Into).is_err());
    assert!(moved(&nodes, helpers, None, Where::Before).is_err());
    // Before itself is where it is.
    assert!(
        moved(&nodes, helpers, Some(helpers), Where::Before)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn names_are_kept_safe() {
    assert_eq!(name("  Data  work ").as_deref(), Some("Data work"));
    assert_eq!(name("a/b\\c:d").as_deref(), Some("a b c d"));
    assert_eq!(name("..").as_deref(), None);
    assert_eq!(name("\n\t").as_deref(), None);
    assert_eq!(
        name(&"x".repeat(200)).unwrap().chars().count(),
        LONGEST_NAME
    );
    assert_eq!(name("Café, 日本").as_deref(), Some("Café, 日本"));
}

#[test]
fn only_what_is_theirs_is_deleted() {
    let c = content();
    let mut nodes = made(&c, Vec::new());
    nodes.push(Node {
        id: 60,
        parent: None,
        place: 9,
        name: "Mine".into(),
        task: None,
        builtin: None,
    });
    nodes.push(own_task(61, Some(60), 0, "a"));
    nodes.push(Node {
        id: 62,
        parent: Some(60),
        place: 1,
        name: "More".into(),
        task: None,
        builtin: None,
    });
    nodes.push(own_task(63, Some(62), 0, "b"));
    let (ids, tasks) = removal(&nodes, 60).unwrap();
    assert_eq!(ids, [60, 61, 62, 63]);
    assert_eq!(tasks, ["own-61", "own-63"]);
    let start = nodes.iter().find(|n| n.name == "Start here").unwrap().id;
    assert!(removal(&nodes, start).unwrap_err().contains("kelve's own"));
    let one = nodes.iter().find(|n| n.name == "one").unwrap().id;
    assert!(removal(&nodes, one).unwrap_err().contains("kelve's own"));
    // A folder of theirs holding one of kelve's.
    let changes = moved(&nodes, one, Some(62), Where::Into).unwrap();
    apply(&mut nodes, &changes);
    assert!(removal(&nodes, 60).unwrap_err().contains("Move them out"));
    assert!(removal(&nodes, 404).is_err());
}

#[test]
fn a_folder_is_exported_with_its_folders_and_file_names() {
    let c = content();
    let mut nodes = made(&c, Vec::new());
    let bigger = nodes
        .iter()
        .find(|n| n.name == "Bigger changes")
        .unwrap()
        .id;
    nodes.push(own_task(70, Some(bigger), 5, "three"));
    nodes.push(own_task(71, Some(bigger), 6, "a/b"));
    let text = |t: &str| Some(format!("{{\"id\": \"{t}\"}}"));
    let paths = |from| -> Vec<String> {
        export(&nodes, from, &text)
            .into_iter()
            .map(|(p, _)| p)
            .collect()
    };
    assert_eq!(
        paths(Some(bigger)),
        [
            "Bigger changes/Helpers/three.json",
            "Bigger changes/three.json",
            "Bigger changes/a b.json",
        ]
    );
    // The whole sandbox, with no folder of its own; the same name twice is
    // told apart.
    let mut all = nodes.clone();
    all.push(own_task(72, None, 9, "one"));
    all.push(own_task(73, None, 10, "One"));
    let got: Vec<String> = export(&all, None, &text)
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert!(got.contains(&"Start here/one.json".to_string()), "{got:?}");
    assert!(
        got.contains(&"one.json".to_string()) && got.contains(&"One 2.json".to_string()),
        "{got:?}"
    );
    // A task alone is its file.
    assert_eq!(paths(Some(70)), ["three.json"]);
    assert!(paths(Some(404)).is_empty());
}

#[test]
fn an_import_keeps_folders_and_names_and_says_what_it_cant_take() {
    let file = |path: &str, text: &str| Incoming {
        path: path.into(),
        text: text.into(),
    };
    let with_key = TASK.replace(
        "\"S.\"",
        "\"S. Its key is sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789.\"",
    );
    let p = plan(&[
        file("Data/Migrations/a schema change.json", TASK),
        file("Data/../../etc/two.json", &with_key),
        file("Data/README.md", "# not a task"),
        file(".hidden/x.json", TASK),
        file("Data/bad.json", "{ \"kelve\": \"task/1\" }"),
        file("Data/.DS_Store", ""),
        file("one.JSON", TASK),
    ]);
    let placed: Vec<(Vec<String>, String)> = p
        .tasks
        .iter()
        .map(|t| (t.folder.clone(), t.name.clone()))
        .collect();
    assert_eq!(
        placed,
        [
            (
                vec!["Data".to_string(), "etc".to_string()],
                "two".to_string()
            ),
            (
                vec!["Data".to_string(), "Migrations".to_string()],
                "a schema change".to_string()
            ),
            (Vec::new(), "one".to_string()),
        ]
    );
    // Its secrets out.
    assert!(
        !p.tasks[0].file.situation.contains("sk-ant"),
        "{}",
        p.tasks[0].file.situation
    );
    // What it couldn't take, by its path, each problem with its line.
    assert!(p.problems.iter().all(|(f, _)| f == "Data/bad.json"));
    assert!(p.problems.iter().any(|(_, x)| x.code == "no-title"));
}

#[test]
fn a_path_is_the_folders_a_node_is_in() {
    let c = content();
    let nodes = made(&c, Vec::new());
    let three = nodes.iter().find(|n| n.name == "three").unwrap().id;
    assert_eq!(path(&nodes, three), ["Bigger changes", "Helpers"]);
    // A loop in a tree that's gone wrong still ends.
    let looped = vec![
        Node {
            id: 1,
            parent: Some(2),
            place: 0,
            name: "a".into(),
            task: None,
            builtin: None,
        },
        Node {
            id: 2,
            parent: Some(1),
            place: 0,
            name: "b".into(),
            task: None,
            builtin: None,
        },
    ];
    let _ = path(&looped, 1);
    let _ = shown(&looped, &|_| None);
    let _ = removal(&looped, 1);
    let _ = export(&looped, Some(1), &|_| None);
}
