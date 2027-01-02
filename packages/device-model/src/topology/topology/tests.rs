use super::*;
use crate::topology::Proof;

fn node(id: &str, kinds: &[Kind]) -> Node {
    Node {
        id: id.into(),
        kinds: kinds.to_vec(),
        ..Node::default()
    }
}

fn source(id: &str, kinds: &[Kind]) -> Node {
    Node {
        source: true,
        ..node(id, kinds)
    }
}

fn sink(id: &str) -> Node {
    Node {
        sink: true,
        ..node(id, &[])
    }
}

fn line(from: &str, to: &str) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        feedback: false,
        proof: Proof::Firmware,
        open: None,
    }
}

const D: &[Kind] = &[Kind::Digital];
const A: &[Kind] = &[Kind::Analog];

/// Two kinds of track into one mix, which also takes an input and feeds a send that returns to it by way of `bus`.
fn made_up() -> Topology {
    Topology::build(
        vec![
            sink("out"),
            node("mix", &[]),
            node("send", &[]),
            source("digital", D),
            node("filter", D),
            source("analog", A),
            source("input", &[]),
        ],
        vec![
            line("digital", "filter"),
            line("filter", "send"),
            line("filter", "mix"),
            line("send", "mix"),
            line("input", "mix"),
            line("analog", "out"),
            line("mix", "out"),
        ],
    )
    .unwrap()
}

fn ids<'a>(nodes: impl IntoIterator<Item = &'a Node>) -> Vec<&'a str> {
    nodes.into_iter().map(Node::id).collect()
}

#[test]
fn nodes_come_in_signal_order_and_else_in_the_given_order() {
    assert_eq!(
        ids(made_up().nodes()),
        ["digital", "filter", "send", "analog", "input", "mix", "out"]
    );
}

#[test]
fn it_says_what_flows_in_and_what_comes_next() {
    let g = made_up();
    assert_eq!(
        g.inputs_of("mix").map(Edge::from).collect::<Vec<_>>(),
        ["filter", "send", "input"]
    );
    assert_eq!(
        g.outputs_of("filter").map(Edge::to).collect::<Vec<_>>(),
        ["send", "mix"]
    );
    assert_eq!(g.node("send").unwrap().id(), "send");
    assert!(g.node("nothing").is_none());
}

#[test]
fn the_path_of_a_kind_runs_from_its_sources_to_the_outputs() {
    let g = made_up();
    assert_eq!(
        ids(g.path(Kind::Digital)),
        ["digital", "filter", "send", "mix", "out"]
    );
    assert_eq!(ids(g.path(Kind::Analog)), ["analog", "out"]);
    assert_eq!(ids(g.path(Kind::Fx)), Vec::<&str>::new());
}

#[test]
fn an_input_is_a_source_that_no_track_has_and_has_a_path_of_its_own() {
    let g = made_up();
    assert_eq!(ids(g.inputs()), ["input"]);
    assert_eq!(ids(g.path_from("input")), ["input", "mix", "out"]);
    // and no track passes it
    assert!(!ids(g.path(Kind::Digital)).contains(&"input"));
}

#[test]
fn shared_nodes_are_those_of_no_kind_of_track() {
    assert_eq!(ids(made_up().shared()), ["send", "input", "mix", "out"]);
}

#[test]
fn what_is_not_a_path_is_refused_with_the_node() {
    use TopologyError::*;
    let refused =
        |nodes: Vec<Node>, edges: Vec<Edge>| Topology::build(nodes, edges).expect_err("refused");
    let s = || source("s", D);
    assert_eq!(
        refused(vec![s(), s(), sink("out")], vec![]),
        DuplicateNode("s".into())
    );
    assert_eq!(
        refused(vec![s(), sink("out")], vec![line("gone", "out")]),
        UnknownFrom {
            to: "out".into(),
            from: "gone".into()
        }
    );
    assert_eq!(
        refused(
            vec![s(), sink("out")],
            vec![line("s", "out"), line("s", "out")]
        ),
        DuplicateLine {
            to: "out".into(),
            from: "s".into()
        }
    );
    assert_eq!(
        refused(
            vec![s(), node("f", A), sink("out")],
            vec![line("s", "f"), line("f", "out")]
        ),
        KindsNeverMeet {
            to: "f".into(),
            from: "s".into()
        }
    );
    assert_eq!(
        refused(
            vec![s(), node("lost", &[]), sink("out")],
            vec![line("s", "out"), line("lost", "out")]
        ),
        Inputs("lost".into())
    );
    assert_eq!(
        refused(
            vec![s(), node("dead", &[]), sink("out")],
            vec![line("s", "out"), line("s", "dead")]
        ),
        Outputs("dead".into())
    );
    assert_eq!(
        refused(
            vec![s(), source("t", &[]), sink("out")],
            vec![line("s", "t"), line("t", "out")]
        ),
        Inputs("t".into())
    );
    assert_eq!(
        refused(
            vec![s(), sink("k"), sink("out")],
            vec![line("s", "k"), line("k", "out")]
        ),
        Outputs("k".into())
    );
    // "after" waits for the loop but is not on it
    assert_eq!(
        refused(
            vec![
                sink("out"),
                node("after", &[]),
                node("a", &[]),
                node("b", &[]),
                s()
            ],
            vec![
                line("s", "a"),
                line("b", "a"),
                line("a", "b"),
                line("b", "after"),
                line("after", "out"),
            ]
        ),
        Cycle("b".into())
    );
}

#[test]
fn a_track_that_reaches_no_output_is_refused() {
    // the analog source flows into a node that only digital tracks have
    let got = Topology::build(
        vec![
            source("s", D),
            source("a", A),
            node("mix", &[]),
            sink("out"),
        ],
        vec![line("s", "mix"), line("mix", "out"), line("a", "mix")],
    );
    assert!(got.is_ok());
    let got = Topology::build(
        vec![source("s", D), node("d", D), source("x", &[]), sink("out")],
        vec![line("s", "d"), line("d", "out"), line("x", "out")],
    );
    assert!(got.is_ok());
    let got = Topology::build(
        vec![
            source("s", D),
            node("mix", &[]),
            node("a", A),
            source("x", &[]),
            sink("out"),
        ],
        vec![
            line("s", "mix"),
            line("mix", "out"),
            line("x", "a"),
            line("a", "out"),
        ],
    );
    // no source of the analog kind reaches "a"
    assert_eq!(
        got.unwrap_err(),
        TopologyError::NoWayOut {
            node: "a".into(),
            kind: Kind::Analog
        }
    );
    // the analog sound goes on only into a node of the digital tracks
    let got = Topology::build(
        vec![source("s", D), source("a", A), node("d", D), sink("out")],
        vec![line("s", "d"), line("d", "out"), line("a", "out")],
    );
    assert!(got.is_ok());
    let got = Topology::build(
        vec![
            source("s", D),
            source("a", A),
            node("mix", &[]),
            node("d", D),
            sink("out"),
        ],
        vec![
            line("s", "mix"),
            line("a", "mix"),
            line("mix", "d"),
            line("d", "out"),
        ],
    );
    assert_eq!(
        got.unwrap_err(),
        TopologyError::NoWayOut {
            node: "mix".into(),
            kind: Kind::Analog
        }
    );
}

fn back(from: &str, to: &str) -> Edge {
    Edge {
        feedback: true,
        ..line(from, to)
    }
}

/// A track through a send and a block, and the block's output back into the send.
fn looped(lines: Vec<Edge>) -> Result<Topology, TopologyError> {
    let mut edges = vec![
        line("s", "send"),
        line("send", "block"),
        line("block", "out"),
    ];
    edges.extend(lines);
    Topology::build(
        vec![
            source("s", D),
            node("send", &[]),
            node("block", &[]),
            sink("out"),
        ],
        edges,
    )
}

#[test]
fn a_marked_feedback_makes_no_loop_and_no_step_of_a_path() {
    let g = looped(vec![back("block", "send")]).unwrap();
    assert_eq!(ids(g.nodes()), ["s", "send", "block", "out"]);
    assert_eq!(ids(g.path(Kind::Digital)), ["s", "send", "block", "out"]);
    assert_eq!(g.inputs_of("send").count(), 2);
    assert_eq!(
        looped(vec![line("block", "send")]).unwrap_err(),
        TopologyError::Cycle("send".into())
    );
}

#[test]
fn a_feedback_that_closes_no_loop_is_refused() {
    assert_eq!(
        looped(vec![back("s", "block")]).unwrap_err(),
        TopologyError::NoLoop {
            to: "block".into(),
            from: "s".into()
        }
    );
}

#[test]
fn a_feedback_is_no_way_out() {
    let got = Topology::build(
        vec![source("s", D), node("a", &[]), node("b", &[]), sink("out")],
        vec![
            line("s", "a"),
            line("a", "b"),
            line("a", "out"),
            back("b", "a"),
        ],
    );
    assert_eq!(got.unwrap_err(), TopologyError::Outputs("b".into()));
}

#[test]
fn a_step_can_only_run_after_a_later_node() {
    let with = |other: &str| {
        let drive = Node {
            or_after: Some(other.into()),
            ..node("drive", &[])
        };
        Topology::build(
            vec![source("s", D), drive, node("filter", &[]), sink("out")],
            vec![
                line("s", "drive"),
                line("drive", "filter"),
                line("filter", "out"),
            ],
        )
    };
    assert_eq!(
        with("filter").unwrap().node("drive").unwrap().or_after(),
        Some("filter")
    );
    for other in ["s", "drive", "gone"] {
        assert_eq!(
            with(other).unwrap_err(),
            TopologyError::OrAfter("drive".into())
        );
    }
}
