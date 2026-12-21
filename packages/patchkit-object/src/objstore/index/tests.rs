use super::*;

fn ix(commit: &str) -> Index {
    Index {
        commit: commit.into(),
        objects: BTreeMap::new(),
    }
}

fn history(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("c{i}")).collect()
}

/// `pick` over a history where only `have` carry an index and `paths` is what differs between any two commits.
fn run(have: &[&str], paths: &[&str], limit: usize, n: usize) -> Result<Index> {
    pick(
        &history(n),
        |c| Ok(have.contains(&c).then(|| ix(c))),
        |_, _| Ok(paths.iter().map(|p| p.to_string()).collect()),
        limit,
    )
}

#[test]
fn the_index_of_the_commit_itself_stands() {
    assert_eq!(
        run(&["c0", "c2"], &["runtime/a.rs"], 5, 6).unwrap().commit,
        "c0"
    );
}

#[test]
fn an_older_index_stands_when_only_documents_changed_since() {
    let got = run(&["c3"], &["docs/a.md", "apps/web/x.ts", "tests/t.rs"], 5, 6).unwrap();
    assert_eq!(got.commit, "c3");
}

#[test]
fn an_older_index_never_stands_for_a_changed_source() {
    let e = run(&["c3"], &["docs/a.md", "runtime/core/x.rs"], 5, 6)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("no objects index for c0")
            && e.contains("c3")
            && e.contains("runtime/core/x.rs"),
        "{e}"
    );
}

#[test]
fn an_index_past_the_limit_is_not_looked_for() {
    let e = run(&["c5"], &[], 3, 6).unwrap_err().to_string();
    assert!(
        e.contains("3 first-parent ancestors") && e.contains("objects-publish"),
        "{e}"
    );
}

#[test]
fn a_history_without_any_index_fails_loudly() {
    assert!(run(&[], &[], 5, 2).is_err());
    assert!(run(&[], &[], 5, 0).is_err());
}
