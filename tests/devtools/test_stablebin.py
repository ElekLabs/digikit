"""The immutable copy of a built binary (tools/devtools/stablebin.py)."""

from __future__ import annotations

import os
import time

from tools.devtools import stablebin


def built(target, content: bytes, name: str = "patchkit"):
    binary = target / "release" / name
    binary.parent.mkdir(parents=True, exist_ok=True)
    binary.write_bytes(content)
    return binary


def age(path) -> None:
    then = time.time() - stablebin.KEEP_SECONDS - 60
    os.utime(path, (then, then))


def test_copy_keeps_the_file_name_and_is_never_modified(tmp_path):
    first = stablebin.stable_copy(built(tmp_path, b"one"))
    assert first.name == "patchkit"
    assert first.parent.parent == tmp_path / "stable"
    inode = first.stat().st_ino
    assert stablebin.stable_copy(built(tmp_path, b"one")) == first
    assert first.stat().st_ino == inode

    second = stablebin.stable_copy(built(tmp_path, b"two"))
    assert second != first
    assert (first.read_bytes(), second.read_bytes()) == (b"one", b"two")


def test_old_copies_of_both_layouts_are_removed(tmp_path):
    old = stablebin.stable_copy(built(tmp_path, b"one"))
    other = stablebin.stable_copy(built(tmp_path, b"drive", "plusdrive"))
    flat = tmp_path / "stable" / "patchkit-0123456789ab"
    flat.write_bytes(b"flat")
    recent = stablebin.stable_copy(built(tmp_path, b"two"))
    for path in (old, other, flat):
        age(path)

    stablebin.stable_copy(built(tmp_path, b"three"))

    assert not old.parent.exists()
    assert not flat.exists()
    assert recent.is_file()
    assert other.is_file()
