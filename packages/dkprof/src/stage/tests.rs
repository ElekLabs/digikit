use super::*;

fn part(stage: &str, id: &str, fns: &[&str]) -> PartRow {
    PartRow {
        stage: stage.into(),
        id: id.into(),
        fns: fns.iter().map(|f| f.to_string()).collect(),
    }
}

fn anchor(name: &str, pm: u64, words: u64) -> Anchor {
    Anchor {
        name: name.into(),
        pm,
        len: words * 2,
    }
}

fn input() -> StageInput {
    StageInput {
        parts: vec![
            part("tracks", "voice", &["f.voice", "f.voice_tail"]),
            part("shared", "maths", &["f.powf"]),
        ],
        anchors: vec![
            anchor("f.voice", 0x100, 0x40),
            anchor("f.voice_tail", 0x200, 0x10),
            anchor("f.powf", 0x300, 0x20),
        ],
    }
}

#[test]
fn a_count_inside_a_function_belongs_to_its_part_and_the_rest_is_unassigned() {
    let t = StageTable::new(&input()).unwrap();
    // 0x13f is the last word of f.voice, 0x140 is past it; 0x305 is in f.powf; 0x10 is in no function
    let r = t
        .sum(&[(0x100, 5), (0x13f, 3), (0x140, 7), (0x205, 2), (0x305, 11), (0x10, 1)], None)
        .unwrap();
    assert_eq!(r.rows[0].count.self_count, 10);
    assert_eq!(r.rows[1].count.self_count, 11);
    assert_eq!(r.unassigned.self_count, 8);
    assert_eq!(r.total.self_count, 29);
}

#[test]
fn the_parts_and_unassigned_add_up_to_the_total() {
    let t = StageTable::new(&input()).unwrap();
    let r = t
        .sum(&[(0x100, 4), (0x300, 6), (0x9999, 5), (0x201, 1)], Some(2.0))
        .unwrap();
    let parts: u64 = r.rows.iter().map(|x| x.count.self_count).sum();
    assert_eq!(parts + r.unassigned.self_count, r.total.self_count);
    assert_eq!(r.total.per_block, Some(8.0));
    let share: f64 = r.rows.iter().map(|x| x.count.share).sum::<f64>() + r.unassigned.share;
    assert!((share - 100.0).abs() < 1e-9);
}

#[test]
fn an_empty_series_has_zero_shares() {
    let r = StageTable::new(&input()).unwrap().sum(&[], None).unwrap();
    assert_eq!(r.total.self_count, 0);
    assert_eq!(r.total.share, 0.0);
}

#[test]
fn a_function_in_two_parts_is_refused() {
    let mut i = input();
    i.parts[1].fns.push("f.voice".into());
    let e = StageTable::new(&i).unwrap_err();
    assert!(e.contains("f.voice"), "{e}");
}

#[test]
fn an_unknown_anchor_is_refused() {
    let mut i = input();
    i.parts[0].fns.push("f.missing".into());
    let e = StageTable::new(&i).unwrap_err();
    assert!(e.contains("f.missing"), "{e}");
}

#[test]
fn two_overlapping_functions_are_refused() {
    let mut i = input();
    i.anchors[1] = anchor("f.voice_tail", 0x120, 0x40);
    assert!(StageTable::new(&i).unwrap_err().contains("overlap"));
}
