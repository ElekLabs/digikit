"""Frame layout, parameter rows and exact reads of tools/sharc_dev/sharc_params.py, on made-up data."""

import pytest

from tools.firmware.query_db import FwError
from tools.sharc_dev import sharc_params as sp
from tools.sharc_dev.sharc_core.values import Affine, Const

# Two tracks of 0x60 mirror bytes and 0x20 frame bytes, then the FX row.
CODE = [
    "pea (DAT_80005000).l",
    "pea (0x200).w",
    "jsr FUN_40001000.l",
    "movea.l A2,A5",
    "pea (0x4).w",
    "pea (0x54,A5)",
    "pea (0x40,A4)",
    "jsr (A1)",
    "lea (0x20,A4),A4",
    "lea (0x60,A5),A5",
    "pea (0x2).w",
    "pea (0x114,A2)",
    "pea (0x80005100).l",
    "jsr (A1)",
]
LISTING = "; handler\n" + "\n".join(
    "%08x  4e71                      %s" % (0x40000000 + 2 * i, text)
    for i, text in enumerate(CODE)
)
LAYOUT = sp.Layout(
    0x200,
    0x20,
    2,
    (sp.Copy("track", 0x40, 4, 25), sp.Copy("master", 0x100, 2, 25)),
)


def test_layout_of_the_frame_copies() -> None:
    assert sp.frame_layout(LISTING) == LAYOUT


def test_a_listing_without_the_fx_copy_is_refused() -> None:
    with pytest.raises(FwError):
        sp.frame_layout(LISTING.replace("pea (0x80005100).l", "pea (0x70000000).l"))


def test_track_and_fx_words_take_their_own_parameters() -> None:
    rows = sp.frame_params(
        LAYOUT,
        [
            (26, "Frequency", "FREQ", "Filter", "high"),
            (25, "Depth", "DPTH", "Chorus", "high"),
            (25, "Value", "VAL", "CC", "high"),
            (25, "Unused", "-", None, "high"),
        ],
    )
    assert [(r.offset, r.stride, r.tracks, r.page) for r in rows] == [
        (0x42, 0x20, 2, "Filter"),
        (0x100, 0, 1, "Chorus"),
    ]
    assert sp.labels(rows, {("Filter", "Frequency"): "cutoff"}) == {
        0x42: ["Filter Frequency (FREQ) cutoff"],
        0x100: ["Chorus Depth (DPTH)"],
    }


def test_only_exact_addresses_count_as_reads() -> None:
    base = 0x250000

    def offset(address):
        return sp.exact_offset(address, base, LAYOUT)

    assert offset(Const(base + 0x62)) == 0x42  # track 1 is named by track 0
    assert offset(Affine(base + 0x42, (("a_R12", 0x20),))) == 0x42
    assert offset(Affine(base + 0x42, (("a_R12", 4),))) is None  # not a track index
    assert offset(Affine(base + 0x100, (("a_R12", 0x20),))) is None
    assert offset(Const(base - 2)) is None
    assert offset({"unknown": "call"}) is None
    # A four-byte load reads two words.
    assert sp.direct_reads([(0x10, 0x12, base + 0x40, 4)], base, LAYOUT) == {
        (0x10, 0x40, 0x12),
        (0x10, 0x42, 0x12),
    }
