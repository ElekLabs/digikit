"""The naming rules of tools/sharc_dev/sharc_working_names.py, on made-up data."""

import pytest

from tools.sharc_dev import sharc_names as sn
from tools.sharc_dev import sharc_observations as so
from tools.sharc_dev import sharc_working_names as wn

FILTER = [
    "Filter:Frequency",
    "Filter:Feedback,Filter:Gain,Filter:Resonance",
    "Filter:Filter Type,Filter:Lowpass Filter,Filter:Q",
    "Filter:Env. Depth",
    "Filter:Key Tracking",
]


@pytest.mark.parametrize(
    "words, name",
    [
        # one page: as many words as fit, then how many are left out
        (FILTER, "filter: derives frequency, resonance, type +2"),
        # pages of one kind
        (["Chorus:Depth", "Reverb:Pre-delay"], "fx: derives depth, pre-delay"),
        (["Sample:Tune,Slice:Tune"], "source: derives tune"),
        # pages of several kinds
        (["Amp:Volume", "Filter:Base"], "derives from several pages (2)"),
        (
            ["Amp:Volume", "Filter:Base", "Master:Ratio", "Delay:Pingpong"],
            "derives many parameters (4)",
        ),
    ],
)
def test_the_first_rule_that_fits_names_the_function(
    words: list[str], name: str
) -> None:
    assert wn.working_name(words) == name
    assert len("~" + name) < 48


def test_only_derived_state_names_a_function() -> None:
    def row(parameter: str, function: int, cls: str) -> so.Observation:
        return so.Observation("img", "frame+2=1", parameter, function, cls, 0.5, 1)

    names = wn.working_names(
        [
            row("Filter:Base", 0x10, "derive"),
            row("Amp:Volume", 0x10, "signal"),
            row("Filter:Base", 0x20, "signal"),
            row("Filter:Base", 0x30, "take"),
        ]
    )
    assert list(names) == [0x10]
    assert (names[0x10].source, names[0x10].name) == (
        "observed",
        "filter: derives base",
    )
    assert sn.symbol_name(0x10, names[0x10]) == "~filter: derives base"
