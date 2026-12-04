use super::*;
use crate::profile::Field;
use dkaddrmap::Cpu;

const BARE: &str = r#"{"schema":"dk.profile/1","run":{"id":"t","target":"host"},"clock":{"source":"s","unit":"insn","sampling":"x"},"raw":[]}"#;

fn ann(series: &str, addr: u64, f: &[(&str, Field)]) -> Annotation {
    Annotation {
        cpu: Cpu::Sharc,
        series: series.into(),
        addr,
        fields: f.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
    }
}

fn n(v: f64) -> Field {
    Field::Num(v)
}

/// A profile without annotations has no tier rows and prints nothing for them.
#[test]
fn no_annotations_no_rows() {
    let p = Profile::parse(BARE).unwrap();
    assert!(rows(&p).is_empty());
    assert_eq!(lines(&rows(&p)), "");
}

/// A root takes the exit that left it most often; other series and other roots' exits are ignored.
#[test]
fn a_root_names_its_most_frequent_exit() {
    let mut p = Profile::parse(BARE).unwrap();
    p.annotations = vec![
        ann(
            TIER_SERIES,
            0x100,
            &[
                ("tier", Field::Str("built".into())),
                ("calls", n(5.0)),
                ("insns", n(400.0)),
            ],
        ),
        ann(
            TIER_SERIES,
            0x200,
            &[
                ("tier", Field::Str("refused".into())),
                ("reason", Field::Str("no loop".into())),
            ],
        ),
        ann(
            EXIT_SERIES,
            0x120,
            &[
                ("root", n(256.0)),
                ("kind", Field::Str("guard".into())),
                ("count", n(2.0)),
            ],
        ),
        ann(
            EXIT_SERIES,
            0x140,
            &[
                ("root", n(256.0)),
                ("kind", Field::Str("stop".into())),
                ("count", n(3.0)),
            ],
        ),
        ann(
            EXIT_SERIES,
            0x300,
            &[
                ("root", n(512.0)),
                ("kind", Field::Str("stop".into())),
                ("count", n(9.0)),
            ],
        ),
        ann("other.series", 0x100, &[("count", n(99.0))]),
    ];
    let r = rows(&p);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].tier, "built");
    assert_eq!((r[0].calls, r[0].insns), (5, 400));
    assert_eq!(r[0].top_exit.as_deref(), Some("0x140:stop x3"));
    assert_eq!(r[1].tier, "refused");
    assert_eq!(r[1].top_exit.as_deref(), Some("0x300:stop x9"));
}
