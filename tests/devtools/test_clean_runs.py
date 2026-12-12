"""clean_runs: only old digi- directories directly under the temp dir, never one in use."""

import os
import time

from tools.devtools import clean_runs
from tools.devtools.clean_runs import Proc


def make(root, name, age_h):
    d = root / name
    d.mkdir()
    (d / "file").write_bytes(b"x")
    t = time.time() - age_h * 3600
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
    monkeypatch.setattr(clean_runs, "list_procs", lambda: ([], None))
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
    for f, secs in (
        ("cells/old.log", old),
        ("cells/new.log", 3600),
        ("samples/old.wav", old),
    ):
        (store / f).write_bytes(b"x")
        age(store / f, secs)
    procs = [Proc(5, 1, 100, f"digi-emud --dir {busy}")]
    got = clean_runs.patchkit_output(store, 14, procs, now=now)
    assert got == [stale, store / "cells" / "old.log"]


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
    # unknown cwd: a relative token naming the entry counts (fail safe)
    assert clean_runs.uses(run, args, "")
    assert not clean_runs.uses(other, args, "")


def test_relevant_executables_by_basename():
    for args in (
        "/usr/local/bin/node a.js",
        "/Library/Frameworks/Python.framework/Resources/Python.app/Contents/MacOS/Python x",
        "python3.12 -m x",
        "/x/digi-emud --run-dir y",
        "/x/coupled-run a",
        "/x/NODE",
    ):
        assert clean_runs._is_relevant(args), args
    for args in ("vim node.txt", "/bin/zsh -c python", "cat /x/python/file", ""):
        assert not clean_runs._is_relevant(args), args


def test_evidence_problem_decides_refusal():
    me = Proc(5, 1, 1, "python -m tools.devtools.clean_runs")
    assert clean_runs.evidence_problem([], True, own_pid=5)
    assert clean_runs.evidence_problem([Proc(9, 1, 1, "/bin/zsh")], True, own_pid=5)
    assert clean_runs.evidence_problem([me], False, own_pid=5)
    assert clean_runs.evidence_problem([me], True, own_pid=5) is None


def test_yes_refuses_without_process_evidence(tmp_path, monkeypatch, capsys):
    old = make(tmp_path, "digi-session-a", 30)
    monkeypatch.setattr(clean_runs, "list_procs", lambda: ([], "ps failed"))
    assert clean_runs.main(["--root", str(tmp_path), "--yes"]) == 2
    assert old.exists() and "refusing" in capsys.readouterr().err
    assert clean_runs.main(["--root", str(tmp_path)]) == 0  # a dry run still lists
    assert old.exists()


def test_tree_bytes_counts_nested_dirs_files_and_links(tmp_path):
    tree = tmp_path / "t"
    (tree / "a" / "b").mkdir(parents=True)
    (tree / "a" / "b" / "f").write_bytes(b"x" * 100_000)
    (tree / "g").write_bytes(b"y" * 50_000)
    (tree / "link").symlink_to(tmp_path)  # not followed
    want = (
        sum(
            os.lstat(os.path.join(d, n)).st_blocks * 512
            for d, dirs, files in os.walk(tree)
            for n in dirs + files
        )
        + os.lstat(tree).st_blocks * 512
    )
    got = clean_runs.tree_bytes(tree)
    assert got == want
    assert got >= 150_000
