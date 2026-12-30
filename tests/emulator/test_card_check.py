"""The content-named card folders that cells mount (tools.emulator.card_check)."""

import threading

import pytest

from tools.control import emu_session
from tools.emulator.card_check import CardFolders, publish

FILES = {"a.wav": b"sound", "digikit/digikit/system.dksp": b"package one"}


def contents(folder):
    return {
        p.relative_to(folder).as_posix(): p.read_bytes()
        for p in folder.rglob("*")
        if p.is_file()
    }


def test_equal_content_is_one_folder_that_is_not_written_again(tmp_path):
    folders = CardFolders(tmp_path)
    first = folders.of(FILES)
    inode = (first / "a.wav").stat().st_ino
    assert folders.of(dict(reversed(FILES.items()))) == first
    assert contents(first) == FILES
    assert (first / "a.wav").stat().st_ino == inode


def test_another_package_is_another_folder_and_leaves_the_first(tmp_path):
    folders = CardFolders(tmp_path)
    first = folders.of(FILES)
    other = FILES | {"digikit/digikit/system.dksp": b"package two"}
    second = folders.of(other)
    assert second != first
    assert contents(first) == FILES and contents(second) == other


def test_a_cell_mounts_its_own_package_after_another_checkout_prepares(
    tmp_path, monkeypatch
):
    package = tmp_path / "system.dksp"
    monkeypatch.setattr(emu_session, "SYSTEM_PACKAGE_FILE", package)
    package.write_bytes(b"lane a")
    a = emu_session.cell_card_folder("dt2", root=tmp_path)
    package.write_bytes(b"lane b")
    b = emu_session.cell_card_folder("dt2", root=tmp_path)
    assert (a / "digikit/digikit/system.dksp").read_bytes() == b"lane a"
    assert (b / "digikit/digikit/system.dksp").read_bytes() == b"lane b"
    assert not (tmp_path / "samples" / "digikit").exists()


def test_two_builders_at_once_end_with_one_complete_folder(tmp_path):
    both = threading.Barrier(2)
    results = []

    def build(folder):
        folder.mkdir()
        (folder / "a").write_bytes(b"whole")
        both.wait(timeout=10)  # neither has published yet

    threads = [
        threading.Thread(
            target=lambda: results.append(publish(tmp_path / "card", build))
        )
        for _ in range(2)
    ]
    for t in threads:
        t.start()
    for t in threads:
        t.join(timeout=10)
    assert results == [tmp_path / "card"] * 2
    assert contents(tmp_path / "card") == {"a": b"whole"}
    assert [p.name for p in tmp_path.iterdir()] == ["card"]


def test_an_interrupted_build_leaves_nothing_under_the_final_name(tmp_path):
    def build(folder):
        folder.mkdir()
        (folder / "a").write_bytes(b"half")
        raise KeyboardInterrupt

    with pytest.raises(KeyboardInterrupt):
        publish(tmp_path / "card", build)
    assert list(tmp_path.iterdir()) == []
