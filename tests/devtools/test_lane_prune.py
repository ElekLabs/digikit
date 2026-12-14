"""lane-prune: which lanes are removed at once and which are kept, and why."""

import subprocess
import sys
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[2] / "tools/devtools/lane-prune.sh"


def git(cwd, *args):
    subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", str(cwd), *args],
        check=True,
        capture_output=True,
    )


@pytest.fixture
def repo(tmp_path):
    """A main tree with an origin and a lanes directory next to it."""
    git(tmp_path, "init", "-q", "--bare", "-b", "main", "origin.git")
    main = tmp_path / "main"
    git(tmp_path, "clone", "-q", "origin.git", "main")
    (main / "f").write_text("x")
    git(main, "add", "f")
    git(main, "commit", "-q", "-m", "init")
    git(main, "push", "-q", "origin", "HEAD:main")
    (tmp_path / "lanes").mkdir()
    return main


def add_lane(main, name):
    lane = main.parent / "lanes" / name
    git(main, "worktree", "add", "-q", "-B", f"lane/{name}", str(lane), "main")
    (main / "out/runs/lanes" / name).mkdir(parents=True)
    return lane


def commit_in(lane, name="work"):
    (lane / name).write_text("x")
    git(lane, "add", name)
    git(lane, "commit", "-q", "-m", name)


def merge_into_origin(main, lane_name):
    git(main, "merge", "-q", f"lane/{lane_name}")
    git(main, "push", "-q", "origin", "HEAD:main")


def prune(main, *names, dry=False):
    only = [a for n in names for a in ("--only", n)]
    args = ["bash", str(SCRIPT), *only, *(["--dry-run"] if dry else [])]
    out = subprocess.run(args, cwd=main, check=True, capture_output=True, text=True)
    return out.stdout


def test_merged_lane_with_history_goes_at_once(repo):
    lane = add_lane(repo, "done")
    commit_in(lane)
    merge_into_origin(repo, "done")
    out = prune(repo, "done")
    assert "removed done (branch lane/done" in out
    assert not lane.exists()
    assert not (repo / "out/runs/lanes/done").exists()


def test_dry_run_removes_nothing(repo):
    lane = add_lane(repo, "done")
    commit_in(lane)
    merge_into_origin(repo, "done")
    out = prune(repo, "done", dry=True)
    assert "would remove done" in out
    assert lane.exists()
    assert (repo / "out/runs/lanes/done").exists()


def test_new_lane_without_commits_waits_for_idle_days(repo):
    lane = add_lane(repo, "fresh")
    out = prune(repo, "fresh")
    assert "kept fresh: new lane without commits" in out
    assert lane.exists()


@pytest.mark.parametrize(
    "setup, reason",
    [
        ("unmerged", "not merged into origin/main"),
        ("dirty", "uncommitted or untracked files"),
    ],
)
def test_work_in_progress_is_kept(repo, setup, reason):
    lane = add_lane(repo, "wip")
    commit_in(lane)
    if setup == "dirty":
        merge_into_origin(repo, "wip")
        (lane / "scratch").write_text("x")
    out = prune(repo, "wip")
    assert f"kept wip: {reason}" in out
    assert lane.exists()


def test_lane_with_a_running_process_is_kept(repo):
    lane = add_lane(repo, "busy")
    commit_in(lane)
    merge_into_origin(repo, "busy")
    proc = subprocess.Popen(
        [sys.executable, "-c", "import time; time.sleep(60)"], cwd=lane
    )
    try:
        out = prune(repo, "busy")
    finally:
        proc.kill()
        proc.wait()
    assert f"kept busy: in use by pid {proc.pid}" in out
    assert lane.exists()
