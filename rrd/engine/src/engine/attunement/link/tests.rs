use super::super::parse::STATE;
use super::config::SAMPLE_NAMES;
use super::join::{links, Named};
use super::records::{difference, reference, text, unsigned};
use super::*;

fn named(path: &str, name: &str, defines: bool, count: u64) -> Named {
    Named {
        path: path.into(),
        // The fixture's language is its file's extension.
        language: path.rsplit('.').next().unwrap().into(),
        name: name.into(),
        defines,
        count,
    }
}

fn pair(from: &str, to: &str) -> (String, String) {
    (from.into(), to.into())
}

#[test]
fn a_file_uses_the_file_that_defines_a_name_it_refers_to() {
    let joined = links(&[
        named("a.rs", "save", false, 3),
        named("a.rs", "close", false, 1),
        named("b.rs", "save", true, 1),
        named("b.rs", "close", true, 1),
        named("c.rs", "save", false, 2),
    ]);
    assert_eq!(joined.len(), 2);
    let a = &joined[&pair("a.rs", "b.rs")];
    assert_eq!((a.names, a.uses, a.sample.as_str()), (2, 4, "close, save"));
    let c = &joined[&pair("c.rs", "b.rs")];
    assert_eq!((c.names, c.uses), (1, 2));
}

#[test]
fn a_name_the_file_defines_itself_and_a_name_two_files_define_join_nothing() {
    let mut twice = vec![
        named("a.rs", "validate", false, 9),
        named("b.rs", "validate", true, 1),
        named("c.rs", "validate", true, 1),
    ];
    assert!(links(&twice).is_empty(), "which of the two is not known");
    twice.pop();
    assert_eq!(links(&twice).len(), 1, "one definer is the file meant");

    let own = links(&[
        named("a.rs", "helper", true, 1),
        named("a.rs", "helper", false, 5),
        named("b.rs", "helper", true, 1),
    ]);
    assert!(own.is_empty(), "the file's own helper is the one it means");
    assert!(links(&[named("a.rs", "nowhere", false, 1)]).is_empty());
}

#[test]
fn a_name_joins_only_within_its_language() {
    let joined = links(&[
        named("tally.py", "Counter", false, 2),
        named("gate.rs", "Counter", true, 1),
        named("count.py", "Counter", true, 1),
    ]);
    assert_eq!(
        joined.keys().cloned().collect::<Vec<_>>(),
        [pair("tally.py", "count.py")],
        "a Python reference is not joined to a Rust definition of the same name"
    );
}

#[test]
fn the_same_names_give_the_same_links_in_any_order() {
    let mut names = vec![
        named("a.rs", "one", false, 1),
        named("b.rs", "one", true, 1),
        named("b.rs", "two", false, 2),
        named("c.rs", "two", true, 1),
    ];
    let forward = links(&names);
    names.reverse();
    assert_eq!(links(&names), forward);
    assert_eq!(
        forward.keys().cloned().collect::<Vec<_>>(),
        [pair("a.rs", "b.rs"), pair("b.rs", "c.rs")]
    );
}

#[test]
fn a_sample_keeps_the_first_few_names_and_the_count_keeps_them_all() {
    let mut names = vec![];
    for index in 0..12 {
        names.push(named("a.rs", &format!("name{index:02}"), false, 1));
        names.push(named("b.rs", &format!("name{index:02}"), true, 1));
    }
    let link = &links(&names)[&pair("a.rs", "b.rs")];
    assert_eq!(link.names, 12);
    assert_eq!(link.sample.split(", ").count(), SAMPLE_NAMES);
    assert!(link.sample.starts_with("name00, name01"));
}

#[test]
fn only_what_differs_is_written_and_what_no_longer_holds_is_retired() {
    let before = links(&[
        named("a.rs", "one", false, 1),
        named("b.rs", "one", true, 1),
        named("a.rs", "two", false, 1),
        named("c.rs", "two", true, 1),
    ]);
    assert_eq!(difference(&before, &before, 7).unwrap(), vec![]);
    // a.rs stops using c.rs and uses b.rs more.
    let after = links(&[
        named("a.rs", "one", false, 4),
        named("b.rs", "one", true, 1),
        named("c.rs", "two", true, 1),
    ]);
    let changes = difference(&before, &after, 9).unwrap();
    assert_eq!(changes.len(), 2);
    assert!(matches!(
        &changes[0],
        RuntimeMutation::Retire { retirement }
            if retirement.effective_at == 9
                && retirement.model == RuntimeLogicalModel::GraphRelation
    ));
    let RuntimeMutation::Relation { relation } = &changes[1] else {
        panic!("the changed link is written");
    };
    assert_eq!(relation.valid_from, 9);
    assert_eq!(relation.from.kind.as_str(), STATE);
    assert_eq!(unsigned(&relation.properties, "uses").unwrap(), 4);
    assert_eq!(text(&relation.properties, "to_path").unwrap(), "b.rs");
    // A pair has one identity whatever its numbers are.
    assert_eq!(
        relation.reference,
        reference(&before[&pair("a.rs", "b.rs")]).unwrap()
    );
}
