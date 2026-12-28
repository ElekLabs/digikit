"""clean_runs: only old digi- directories directly under the temp dir, never one in use."""

import os
import time

import pytest

from tools.devtools import clean_runs
from tools.devtools import newest_mtime as newest_mtime_module
from tools.devtools.clean_runs import Proc
from tools.emulator.card_check import CardFolders

ME = Proc(os.getpid(), 1, 1, "python -m tools.devtools.clean_runs")


def make(root, name, age_h):
    d = root / name
    d.mkdir()
    (d / "file").write_bytes(b"x")
    t = time.time() - age_h * 3600
    os.utime(d / "file", (t, t))
    os.utime(d, (t, t))
    return d


def test_prefix_and_age(tmp_path):
    old = make(tmp_path, "digi-session-a", 30)
    make(tmp_path, "digi-session-new", 1)
    make(tmp_path, "other-old", 30)
    (tmp_path / "digi-file").write_text("not a directory")
    assert clean_runs.candidates(tmp_path, 24, []) == [old.resolve()]


def test_in_use_by_command_line_or_cwd(tmp_path):
    named = make(tmp_path, "digi-session-named", 30)
    cwd = make(tmp_path, "digi-session-cwd", 30)
    free = make(tmp_path, "digi-session-free", 30)
    procs = [
        Proc(10, 2, 100, f"/x/digi-emud-abc --run-dir {named}"),
        Proc(11, 2, 100, "node worker.js", cwd=str(cwd / "sub")),
        Proc(12, 2, 100, f"vim {free}"),  # not an emulator or node process
    ]
    assert clean_runs.candidates(tmp_path, 24, procs) == [free.resolve()]


def test_symlink_out_of_temp_is_refused(tmp_path):
    outside = tmp_path / "outside"
    outside.mkdir()
    root = tmp_path / "tmp"
    root.mkdir()
    (root / "digi-link").symlink_to(outside, target_is_directory=True)
    assert clean_runs.candidates(root, 0, []) == []


def test_main_dry_run_keeps_and_yes_deletes(tmp_path, monkeypatch, capsys):
    old = make(tmp_path, "digi-session-a", 30)
    monkeypatch.setattr(clean_runs, "list_procs", lambda: [ME])
    assert clean_runs.main(["--root", str(tmp_path)]) == 0
    assert old.exists() and "would remove" in capsys.readouterr().out
    assert clean_runs.main(["--root", str(tmp_path), "--yes"]) == 0
    assert not old.exists()


def test_orphans_only_digi_emud_with_parent_1():
    procs = [
        Proc(1, 1, 5, "digi-emud a"),
        Proc(2, 1, 5, "node x"),
        Proc(3, 99, 5, "digi-emud b"),
    ]
    assert [p.pid for p in clean_runs.orphans(procs)] == [1]


def test_dated_run_dirs_by_age_at_depth_one_or_two(tmp_path):
    (tmp_path / "all").mkdir()
    old_top = make(tmp_path, "20261101-main", 30 * 24)
    old_nested = make(tmp_path / "all", "20261102-120000", 30 * 24)
    make(tmp_path, "20261120-new", 24)
    make(tmp_path, "scratch-old", 30 * 24)  # not dated
    found = clean_runs.dated_run_dirs(tmp_path, 14, [])
    assert found == sorted([old_top.resolve(), old_nested.resolve()])
    assert clean_runs.dated_run_dirs(tmp_path / "missing", 14, []) == []


def test_patchkit_output_age_and_in_use(tmp_path):
    store = tmp_path
    now = time.time()
    old = 20 * 86400

    def age(path, secs):
        os.utime(path, (now - secs, now - secs))

    stale = store / "run-devreload-x-a"
    live = store / "run-devreload-x-b"
    fresh = store / "run-devreload-x-c"
    busy = store / "run-devreload-x-d"
    for d in (stale, live, fresh, busy):
        d.mkdir()
        (d / "x").write_bytes(b"x")
    (live / "x").write_bytes(b"y")  # a recent write inside keeps the directory
    for d in (stale, live, busy):
        age(d, old)
    age(stale / "x", old)
    age(busy / "x", old)
    age(live / "x", 3600)
    (store / "cells").mkdir()
    (store / "samples").mkdir()
    used = store / "card-content" / "used"
    unused = store / "card-content" / "unused"
    for d, secs in ((used, 3600), (unused, old)):
        d.mkdir(parents=True)
        age(d, secs)
    for f, secs in (
        ("cells/old.log", old),
        ("cells/new.log", 3600),
        ("samples/old.wav", old),
    ):
        (store / f).write_bytes(b"x")
        age(store / f, secs)
    procs = [Proc(5, 1, 100, f"digi-emud --dir {busy}")]
    got = clean_runs.patchkit_output(store, 14, procs, now=now)
    assert got == [stale, store / "cells" / "old.log", unused]


def test_uses_resolves_symlinked_paths(tmp_path):
    real = tmp_path / "shared" / "runs" / "20260101-x"
    real.mkdir(parents=True)
    (tmp_path / "lane").mkdir()
    (tmp_path / "lane" / "out").symlink_to(tmp_path / "shared")
    via_lane = tmp_path / "lane" / "out" / "runs" / "20260101-x"
    other = tmp_path / "shared" / "runs" / "20260101-y"
    other.mkdir()
    assert clean_runs.uses(real, f"python -m tool --dir={via_lane}/sub", "")
    assert clean_runs.uses(real, "python -m tool", str(via_lane))
    assert not clean_runs.uses(real, f"python {other}", str(other))
    procs = [Proc(7, 1, 10, f"/venv/bin/python run.py {via_lane}")]
    assert clean_runs.in_use(real, procs)
    assert not clean_runs.in_use(other, procs)


def test_relative_arg_resolves_against_the_process_cwd(tmp_path, monkeypatch):
    real_out = tmp_path / "real-out"
    run = real_out / "runs" / "patchkit" / "run-devreload-x"
    run.mkdir(parents=True)
    other = real_out / "runs" / "patchkit" / "run-devreload-y"
    other.mkdir()
    lane = tmp_path / "lane"
    lane.mkdir()
    (lane / "out").symlink_to(real_out, target_is_directory=True)
    elsewhere = tmp_path / "elsewhere"
    elsewhere.mkdir()
    monkeypatch.chdir(elsewhere)
    args = "node x.js --dir=out/runs/patchkit/run-devreload-x"
    assert clean_runs.uses(run, args, str(lane))
    assert not clean_runs.uses(other, args, str(lane))

    # unknown cwd: the relative token is not resolved against our own cwd
    (elsewhere / "out").symlink_to(real_out, target_is_directory=True)
    assert not clean_runs.uses(run, args, "")


def test_yes_refuses_when_ps_is_empty(tmp_path, monkeypatch, capsys):
    old = make(tmp_path, "digi-session-a", 30)
    monkeypatch.setattr(clean_runs, "list_procs", lambda: [])
    assert clean_runs.main(["--root", str(tmp_path), "--yes"]) == 2
    assert old.exists() and "refusing" in capsys.readouterr().err
    assert clean_runs.main(["--root", str(tmp_path)]) == 0  # a dry run still lists
    assert old.exists()


def test_unsure_age_raises_and_the_entry_is_kept(tmp_path, monkeypatch):
    old = make(tmp_path, "digi-session-a", 30)
    real_lstat = os.lstat

    def lstat(p, *a, **k):
        if os.path.basename(p) == "file":
            raise FileNotFoundError(p)
        return real_lstat(p, *a, **k)

    monkeypatch.setattr(newest_mtime_module.os, "lstat", lstat)
    with pytest.raises(OSError):
        newest_mtime_module.newest_mtime(old)
    monkeypatch.undo()

    def unsure(path):
        raise OSError("vanished")

    monkeypatch.setattr(clean_runs, "newest_mtime", unsure)
    assert clean_runs.candidates(tmp_path, 24, []) == []


def test_entry_with_recent_nested_file_is_kept_and_all_old_is_selected(tmp_path):
    old = 30 * 24 * 3600
    now = time.time()
    store = tmp_path / "runs"
    (store / "20260101-a" / "sub").mkdir(parents=True)
    (store / "20260101-b" / "sub").mkdir(parents=True)
    for name, nested_age in (("20260101-a", 60), ("20260101-b", old)):
        d = store / name
        (d / "sub" / "f").write_bytes(b"x")
        for p in (d / "sub" / "f", d / "sub", d):
            os.utime(p, (now - (nested_age if p.name == "f" else old),) * 2)
    assert clean_runs.dated_run_dirs(store, 14, [], now=now) == [
        (store / "20260101-b").resolve()
    ]


def card_entry(tmp_path, files):
    folders = CardFolders(tmp_path / "card-content")
    entry = folders.of(files)
    month_ago = time.time() - 30 * 86400
    for path in (*entry.iterdir(), entry):
        os.utime(path, (month_ago, month_ago))
    return folders, entry


def test_a_card_removal_that_fails_half_way_leaves_nothing_under_the_name(
    tmp_path, monkeypatch
):
    files = {"a": b"one", "b": b"two"}
    folders, entry = card_entry(tmp_path, files)
    monkeypatch.setattr(
        clean_runs.shutil, "rmtree", lambda path, **_: (path / "a").unlink()
    )
    assert clean_runs.remove(entry, 14)
    assert not entry.exists()
    monkeypatch.undo()
    again = folders.of(files)
    assert sorted(p.name for p in again.iterdir()) == ["a", "b"]
    [left] = [p for p in entry.parent.iterdir() if p != again]
    later = time.time() + 30 * 86400
    assert left in clean_runs.patchkit_output(tmp_path, 14, [], now=later)


def test_a_card_entry_used_after_it_was_listed_stays(tmp_path):
    files = {"a": b"one"}
    folders, entry = card_entry(tmp_path, files)
    assert clean_runs.patchkit_output(tmp_path, 14, []) == [entry]
    folders.of(files)
    assert not clean_runs.remove(entry, 14)
    assert (entry / "a").read_bytes() == b"one"
