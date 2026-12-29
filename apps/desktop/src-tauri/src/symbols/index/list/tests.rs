use super::super::tests::Release;
use super::*;

/// The first letter of each row's kind and its entry or name.
fn rows(page: &Page) -> Vec<String> {
    page.rows
        .iter()
        .map(|row| match row {
            Row::Parameter(parameter) => format!("{} {}", parameter.page, parameter.name),
            Row::Function { function, .. } => format!("{:x}", function.entry),
        })
        .collect()
}

fn counts(page: &Page) -> [usize; 3] {
    [0, 1, 2].map(|at| page.sections[at].count)
}

fn ask(release: &Release, query: Query) -> Page {
    release.index().list(&query).unwrap()
}

fn all() -> Query {
    Query {
        limit: 200,
        ..Query::default()
    }
}

fn typed(text: &str) -> Query {
    Query {
        text: text.into(),
        ..all()
    }
}

#[test]
fn no_text_lists_everything_parameters_by_page_then_named_functions_by_source() {
    let page = ask(&Release::new(), all());
    assert_eq!(counts(&page), [3, 6, 2]);
    assert_eq!(
        rows(&page),
        [
            "Filter Frequency",
            "Filter Q",
            "Amp Decay Time",
            // declared, finding, observed, carried, then without a name by address
            "1000",
            "1100",
            "1200",
            "1500",
            "1300",
            "1400",
            "40001000",
            "40002000",
        ]
    );
    assert_eq!(page.via, None);
}

#[test]
fn a_parameter_page_keeps_together_in_the_order_of_the_table() {
    let release = Release::new();
    std::fs::remove_file(&release.main).unwrap();
    release.change(
        "INSERT INTO xr_parameter VALUES ('Filter/Gain@37', 'Filter', 'Gain', 'G', 'track', NULL)",
    );
    let page = ask(&release, all());
    assert_eq!(
        rows(&page)[..4],
        [
            "Filter Frequency",
            "Filter Q",
            "Filter Gain",
            "Amp Decay Time"
        ]
    );
}

#[test]
fn a_text_narrows_the_same_list_and_puts_what_was_typed_first() {
    let page = ask(&Release::new(), typed("filter"));
    assert_eq!(counts(&page), [2, 5, 1]);
    // the exact title, then the title that starts with it, then the list's own order
    assert_eq!(
        rows(&page)[2..],
        ["1500", "1100", "1200", "1300", "1400", "40002000"]
    );
}

#[test]
fn a_name_that_has_the_text_comes_before_a_string_that_is_the_text() {
    let release = Release::new();
    release.change(
        "INSERT INTO x_search VALUES ('string', 0x1400, NULL, 'knob', '0x9000'), \
         ('function', 0x1400, NULL, 'FUN_1400', 'knob')",
    );
    release.change("DELETE FROM x_search WHERE entry = 0x1400 AND body = 'knob'");
    // 0x1200 'Convert knob value' has it in its name, 0x1400 only as a string, 0x1100 in its text
    assert_eq!(
        rows(&ask(&release, typed("knob"))),
        ["1200", "1100", "1400"]
    );
}

#[test]
fn an_ai_note_is_found_last_and_shows_no_text_in_the_list() {
    let release = Release::new();
    release
        .change("INSERT INTO x_search VALUES ('function', 0x1000, NULL, 'Voice block', 'buffers')");
    // 0x1400 has the word only in its AI note
    let page = ask(&release, typed("buffers"));
    assert_eq!(rows(&page), ["1000", "1400"]);
    assert!(matches!(&page.rows[1], Row::Function { string: None, .. }));
}

#[test]
fn names_the_parameter_that_alone_was_found() {
    let release = Release::new();
    let found = ask(&release, typed("cutoff"));
    assert_eq!(rows(&found)[0], "Filter Frequency");
    assert_eq!(found.via.as_deref(), Some("Filter/Frequency@36"));
    assert_eq!(ask(&release, typed("filter")).via, None);
}

#[test]
fn finds_a_string_and_an_address_with_or_without_0x() {
    let release = Release::new();
    let found = ask(&release, typed("example string"));
    assert_eq!(rows(&found), ["1400"]);
    let Row::Function { string, .. } = &found.rows[0] else {
        panic!("a function")
    };
    assert_eq!(string.as_deref(), Some("example filter string"));
    for text in ["0x1100", "1100", "FUN_1100"] {
        assert_eq!(rows(&ask(&release, typed(text)))[0], "1100", "{text}");
    }
}

#[test]
fn narrows_by_processor_and_name_and_takes_any_text_as_text() {
    let release = Release::new();
    let sharc = ask(
        &release,
        Query {
            cpu: Some(Processor::Sharc),
            named_only: true,
            ..all()
        },
    );
    assert_eq!(counts(&sharc), [3, 4, 0]);
    assert_eq!(rows(&sharc)[3..], ["1000", "1100", "1200", "1500"]);
    let main = ask(
        &release,
        Query {
            cpu: Some(Processor::Coldfire),
            ..all()
        },
    );
    assert_eq!(counts(&main), [3, 0, 2]);
    for text in ["\"", "%", "a'b OR (", "-x"] {
        ask(&release, typed(text));
    }
}

/// Many made-up functions: every third has a name.
fn many() -> Release {
    let release = Release::new();
    release.change(
        "DELETE FROM xr_function; DELETE FROM x_search WHERE kind <> 'parameter';
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 499)
         INSERT INTO xr_function (entry, name, name_source)
         SELECT 0x2000 + i, CASE WHEN i % 3 = 0 THEN printf('Made up %03d', 499 - i) END,
                CASE WHEN i % 3 = 0 THEN 'note' END FROM n;
         INSERT INTO x_search
         SELECT 'function', entry, NULL, coalesce(name, printf('FUN_%x', entry)),
                printf('0x%x', entry) FROM xr_function;",
    );
    release
}

#[test]
fn the_pages_of_a_long_list_join_into_the_whole_list_and_count_all_of_it() {
    let release = many();
    for text in ["", "made"] {
        let whole: Vec<String> = (0..)
            .step_by(70)
            .map(|offset| {
                ask(
                    &release,
                    Query {
                        offset,
                        limit: 70,
                        ..typed(text)
                    },
                )
            })
            .take_while(|page| !page.rows.is_empty())
            .flat_map(|page| rows(&page))
            .collect();
        let total: usize = counts(&ask(&release, typed(text))).iter().sum();
        assert_eq!(whole.len(), total, "{text}");
        let mut unique = whole.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), total, "{text}");
    }
    let named = ask(&release, typed("made"));
    assert_eq!(counts(&named), [0, 167, 0]);
    // by name, not by address
    assert_eq!(rows(&named)[0], format!("{:x}", 0x2000 + 498));
}

#[test]
fn a_written_database_gives_another_revision() {
    let release = Release::new();
    let before = ask(&release, all()).revision;
    assert_eq!(ask(&release, all()).revision, before);
    release.change("INSERT INTO xr_string VALUES (1, 0x1000, printf('%.*c', 20000, 'x'))");
    assert_ne!(ask(&release, all()).revision, before);
}
