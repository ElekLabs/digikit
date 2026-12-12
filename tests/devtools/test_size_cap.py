"""size_cap: eviction order, grace period and keep-list; pid_dirs: which process directories go."""

import os

from tools.devtools import pid_dirs, size_cap
from tools.devtools.size_cap import Entry


def entry(name, mtime, size, tmp):
    return Entry(tmp / name, mtime, size)


def test_oldest_first_until_it_fits(tmp_path):
    es = [
        entry("c", 30, 10, tmp_path),
        entry("a", 10, 10, tmp_path),
        entry("b", 20, 10, tmp_path),
    ]
    got = size_cap.victims(es, 15, now=1000)
    assert [e.path.name for e in got] == ["a", "b"]


def test_grace_and_keep_stay_and_zero_is_no_cap(tmp_path):
    es = [
        entry("a", 10, 10, tmp_path),
        entry("b", 990, 10, tmp_path),
        entry("c", 20, 10, tmp_path),
    ]
    got = size_cap.victims(
        es, 5, grace_s=100, keep=frozenset({tmp_path / "a"}), now=1000
    )
    assert [e.path.name for e in got] == ["c"]
    assert size_cap.victims(es, 0, now=1000) == []


def test_entry_age_is_its_newest_file(tmp_path):
    old, used = tmp_path / "old", tmp_path / "used"
    for d in (old, used):
        d.mkdir()
        (d / "f").write_bytes(b"x" * 8192)
        os.utime(d, (100, 100))
        os.utime(d / "f", (100, 100))
    os.utime(used / "f", (500, 500))
    ages = {e.path.name: e.mtime for e in size_cap.scan(tmp_path)}
    assert ages == {"old": 100, "used": 500}
    gone = size_cap.evict(tmp_path, 1, now=1000)
    assert [e.path.name for e in gone][0] == "old"
    assert not old.exists()


def test_dead_pid_dirs(tmp_path):
    for name in ("111", "222", "333", "444", "name"):
        (tmp_path / name).mkdir()
    old, new = 1000.0, 99990.0
    for name in ("111", "222", "444"):
        os.utime(tmp_path / name, (old, old))
    os.utime(tmp_path / "333", (new, new))
    got = pid_dirs.dead_dirs(
        tmp_path, 86400, own_pid=444, now=100000.0, running=lambda pid: pid == 222
    )
    assert [d.name for d in got] == ["111"]


def test_pattern_and_grace_pick_only_old_images(tmp_path):
    for name, mtime in (("old.img", 100), ("new.img", 990), ("other.tmp", 100)):
        (tmp_path / name).write_bytes(b"x" * 8192)
        os.utime(tmp_path / name, (mtime, mtime))
    got = size_cap.evict(
        tmp_path, 1, grace_s=100, pattern="*.img", now=1000, dry_run=True
    )
    assert [e.path.name for e in got] == ["old.img"]


def test_malformed_cap_warns_and_uses_default(monkeypatch, capsys):
    monkeypatch.setenv("X_CAP", "eight")
    assert size_cap.cap_bytes("X_CAP", 8) == 8 << 30
    assert "X_CAP" in capsys.readouterr().err
    monkeypatch.setenv("X_CAP", "0")
    assert size_cap.cap_bytes("X_CAP", 8) == 0


def test_flat_scan_sizes_one_level_and_lists_dot_entries(tmp_path):
    d = tmp_path / ".hidden"
    (d / "sub").mkdir(parents=True)
    (d / "f").write_bytes(b"x" * 10)
    (d / "sub" / "deep").write_bytes(b"y" * 1000)  # below the first level: not counted
    (tmp_path / "file").write_bytes(b"z")  # not a directory: not an entry
    got = size_cap.scan(tmp_path, flat=True, apparent=True)
    assert [(e.path.name, e.size) for e in got] == [
        (".hidden", 10 + (d / "sub").stat().st_size)
    ]
    assert (
        size_cap.scan(tmp_path, apparent=True) != got
    )  # the default skips dot entries
