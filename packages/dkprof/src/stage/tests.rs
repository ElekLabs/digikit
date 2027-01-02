use super::*;

fn part(stage: &str, id: &str, fns: &[&str]) -> PartRow {
    PartRow {
        stage: stage.into(),
        id: id.into(),
        fns: fns.iter().map(|f| f.to_string()).collect(),
        nodes: vec![],
        outside: None,
    }
}

fn anchor(name: &str, pm: u64, words: u64) -> Anchor {
    let text = format!(
        "[[anchor]]\nname = \"{name}\"\ncpu = \"sharc\"\naddr = 0\npm = {pm}\nlen = {}\nsha256 = \"\"\nmark = \"\"\nrule = \"\"\n",
        words * 2
    );
    dkports::anchors_of(&text).unwrap().remove(0)
}

fn input() -> StageParts {
    StageParts {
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
    let r = t.sum(
        &[
            (0x100, 5),
            (0x13f, 3),
            (0x140, 7),
            (0x205, 2),
            (0x305, 11),
            (0x10, 1),
        ],
        None,
    );
    assert_eq!(r.rows[0].count.self_count, 10);
    assert_eq!(r.rows[1].count.self_count, 11);
    assert_eq!(r.unassigned.self_count, 8);
    assert_eq!(r.total.self_count, 29);
}

#[test]
fn the_parts_and_unassigned_add_up_to_the_total() {
    let t = StageTable::new(&input()).unwrap();
    let r = t.sum(
        &[(0x100, 4), (0x300, 6), (0x9999, 5), (0x201, 1)],
        Some(2.0),
    );
    let parts: u64 = r.rows.iter().map(|x| x.count.self_count).sum();
    assert_eq!(parts + r.unassigned.self_count, r.total.self_count);
    assert_eq!(r.total.per_block, Some(8.0));
    let share: f64 = r.rows.iter().map(|x| x.count.share).sum::<f64>() + r.unassigned.share;
    assert!((share - 100.0).abs() < 1e-9);
}

#[test]
fn a_row_names_the_nodes_that_share_its_sum_or_why_it_is_in_none() {
    let mut i = input();
    i.parts[0].nodes = vec!["send.chorus".into(), "send.delay".into()];
    i.parts[1].outside = Some("helpers".into());
    let r = StageTable::new(&i).unwrap().sum(&[(0x100, 4)], None);
    assert_eq!(r.rows[0].nodes, ["send.chorus", "send.delay"]);
    assert_eq!(r.rows[0].count.self_count, 4);
    assert_eq!(r.rows[1].outside.as_deref(), Some("helpers"));
    let shown = text(&r);
    assert!(shown.contains("send.chorus, send.delay") && shown.contains("helpers"));
}

#[test]
fn an_empty_series_has_zero_shares() {
    let r = StageTable::new(&input()).unwrap().sum(&[], None);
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

fn calibration(block_cycles: Option<u64>) -> Calibration {
    serde_json::from_value(serde_json::json!({
        "schema": "dk.calibration/1",
        "key": {"device": "dt2", "block_cycles": block_cycles, "device_unit": "cycles"},
        "dsp": {"factor": {"fit": 1.5, "budget": 2.0}, "error": {"n": 0, "mean": 0.0, "worst_under": 0.0},
                "steady": {"n": 0, "mean": 0.0, "worst_under": 0.0}, "spread": 0.0, "pairs": []},
        "refused": [], "warnings": []
    }))
    .unwrap()
}

#[test]
fn a_calibration_adds_cycles_per_block_with_the_factor_of_the_dsp_rows() {
    let mut r = StageTable::new(&input())
        .unwrap()
        .sum(&[(0x100, 40), (0x300, 10)], Some(2.0));
    r.calibrate(&calibration(Some(100)));
    let c = Calibration::dsp_estimate(&calibration(Some(100)), 20.0).unwrap();
    assert_eq!(r.rows[0].count.est_cycles, Some(c.cycles));
    assert_eq!(r.rows[0].count.est_cycles, Some(30.0));
    // the share of a block uses the budget factor, as the estimate of a row does
    assert_eq!(r.rows[0].count.pct_of_block, Some(40.0));
    assert!(text(&r).contains("cyc/blk"));
}

#[test]
fn without_a_block_length_or_blocks_there_is_no_share_or_estimate() {
    let mut r = StageTable::new(&input())
        .unwrap()
        .sum(&[(0x100, 4)], Some(2.0));
    r.calibrate(&calibration(None));
    assert!(r.rows[0].count.est_cycles.is_some());
    assert_eq!(r.rows[0].count.pct_of_block, None);
    let mut r = StageTable::new(&input()).unwrap().sum(&[(0x100, 4)], None);
    r.calibrate(&calibration(Some(100)));
    assert_eq!(r.rows[0].count.est_cycles, None);
}

#[test]
fn a_port_text_with_a_duplicated_anchor_gives_a_stages_reason_naming_it() {
    let one = "[[anchor]]\nname = \"f.voice\"\ncpu = \"sharc\"\naddr = 0\npm = 1\nlen = 2\nsha256 = \"\"\nmark = \"\"\nrule = \"\"\n";
    let input = StageInput {
        device: "dn2".into(),
        unavailable: None,
        chain: Some(include_str!("../../../../devices/digitakt-ii-chain.toml").into()),
        port: Some(format!("{one}{one}")),
    };
    let e = input.read().unwrap_err();
    assert!(e.contains("f.voice") && e.contains("twice"), "{e}");
}
