"""Which function has which AI note (tools/sharc_dev/sharc_ai_notes.py), on made-up data."""

from tools.sharc_dev import sharc_ai_notes as an


def record(entry: int, role: str) -> tuple:
    return (entry, role, "summary", "", "", "medium")


def test_notes_are_carried_only_between_hashes_that_are_unique_on_both_sides() -> None:
    notes = {a: record(a, "role %x" % a) for a in (0x1, 0x2, 0x3)}
    old = {0x1: "one", 0x2: "twice_here", 0x3: "twice_there", 0x4: "twice_there"}
    new = {0x10: "one", 0x20: "twice_here", 0x21: "twice_here", 0x30: "twice_there"}
    assert an.carried(notes, old, new, "old-1.0") == {
        0x10: an.AiNote("role 1", "summary", "medium", "old-1.0", 0x1)
    }


def test_a_note_of_the_image_itself_is_kept_under_its_release() -> None:
    assert an.of_image("img", {0x10: record(0x10, "")}, {}) == {
        0x10: an.AiNote("", "summary", "medium", "img", 0x10)
    }
