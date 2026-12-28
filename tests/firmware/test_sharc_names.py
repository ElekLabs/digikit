"""Name precedence of tools/sharc_dev/sharc_names.py, on made-up data."""

import pytest

from tools.sharc_dev import sharc_names as sn


def name(source: str, text: str = "x") -> sn.Name:
    return sn.Name(text, source, "", "O", "")


def test_the_first_source_wins_whatever_the_order_of_the_inputs() -> None:
    found = sn.choose(
        [
            {0x10: name("rule"), 0x20: name("rule"), 0x30: name("rule")},
            {0x10: name("carried"), 0x20: name("carried")},
            {0x10: name("port", "declared")},
            {0x10: name("finding"), 0x20: name("finding")},
        ]
    )
    assert {a: n.source for a, n in found.items()} == {
        0x10: "port",
        0x20: "finding",
        0x30: "rule",
    }


def test_only_a_function_anchor_at_the_entry_names_it() -> None:
    anchors = {
        0x10: [("dsp.a.site.x", 0x10, "D", ""), ("dsp.a.fn.run", 0x10, "D", "runs")],
        0x20: [("dsp.a.fn.inner", 0x24, "D", "")],
    }
    assert sn.port_names(anchors) == {
        0x10: sn.Name("dsp.a.fn.run", "port", "declared anchor", "D", "runs")
    }


def test_notes_are_carried_only_between_hashes_that_are_unique_on_both_sides() -> None:
    def note(entry: int, role: str) -> tuple:
        return (entry, role, "summary", "", "", "medium")

    notes = {a: note(a, "role %x" % a) for a in (0x1, 0x2, 0x3)}
    old = {0x1: "one", 0x2: "twice_here", 0x3: "twice_there"}
    new = {0x10: "one", 0x20: "twice_here", 0x21: "twice_here", 0x30: "twice_there"}
    old[0x4] = "twice_there"
    carried = sn.carried_names(notes, old, new, "old-1.0")
    assert list(carried) == [0x10]
    assert carried[0x10].name == "role 1"
    assert carried[0x10].ref == "old-1.0 0x000001, confidence medium"


def test_rule_labels_skip_the_unclassified_and_keep_the_address() -> None:
    names = sn.rule_names({0x10: "filter", 0x20: sn.UNLABELLED, 0x30: ""})
    assert list(names) == [0x10]
    assert sn.symbol_name(0x10, names[0x10]) == "~FUN_000010 (filter)"


def test_only_declared_and_checked_names_are_bare_in_symbols() -> None:
    bare = {s: sn.symbol_name(0x10, name(s, "n")) for s in ("port", "finding")}
    marked = {s: sn.symbol_name(0x10, name(s, "n")) for s in ("note", "carried")}
    assert set(bare.values()) == {"n"} and set(marked.values()) == {"~n"}


def test_finding_names_are_read_from_the_file_of_the_image(tmp_path) -> None:
    (tmp_path / "img.toml").write_text(
        '[[function]]\naddr = 0x10\nname = "n"\nfinding = "72"\nmark = "D"\ntext = "t"\n'
    )
    assert sn.finding_names("img", str(tmp_path)) == {
        0x10: sn.Name("n", "finding", "72", "D", "t")
    }
    assert sn.finding_names("other", str(tmp_path)) == {}


def candidate(
    source: str, confidence: str = "", carried_from: tuple[str, int] | None = None
) -> sn.Name:
    text = " ".join(filter(None, (source, confidence, carried_from and "paired")))
    return sn.Name(text, source, "", "O", "does it.", confidence, carried_from)


BEST_FIRST = [
    candidate("port"),
    candidate("finding"),
    candidate("note"),
    candidate("carried", "medium"),
    candidate("observed"),
    candidate("observed", carried_from=("dt2-0", 1)),
    candidate("carried", "low"),
    candidate("rule"),
]


@pytest.mark.parametrize(
    "better, worse",
    list(zip(BEST_FIRST, BEST_FIRST[1:], strict=False)),
    ids=lambda name: name.name,
)
def test_a_hand_read_name_ranks_above_an_observation_unless_it_is_doubtful(
    better: sn.Name, worse: sn.Name
) -> None:
    assert sn.choose([{1: worse}, {1: better}]) == {1: better}


@pytest.mark.parametrize(
    "source, mark",
    [
        ("port", "sure"),
        ("finding", "sure"),
        ("note", "guess"),
        ("carried", "guess"),
        ("observed", "guess"),
        ("rule", "guess"),
    ],
)
def test_only_declared_and_checked_names_are_sure(source: str, mark: str) -> None:
    assert sn.mark_of(source) == mark


def test_an_observed_name_reaches_the_strict_pair_only_and_says_from_where() -> None:
    peer = {0x100: sn.Name("filter: derives base", "observed", "", "D", "")}
    paired = sn.observed_on_peer(
        {0x10: (0x100, "strict"), 0x20: (0x100, "shape")}, peer, "dt2-0"
    )
    assert list(paired) == [0x10]
    assert (paired[0x10].source, paired[0x10].carried_from) == (
        "observed",
        ("dt2-0", 0x100),
    )
