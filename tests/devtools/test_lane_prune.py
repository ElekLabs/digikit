"""lane-prune: which lanes are removed at once and which are kept, and why."""

import json
import os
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


def add_lane(main, name, base_file=True):
    """What lane.sh does: a worktree on lane/NAME and the commit it started from."""
    lane = main.parent / "lanes" / name
    git(main, "worktree", "add", "-q", "-B", f"lane/{name}", str(lane), "main")
    if base_file:
        gitdir = subprocess.run(
            ["git", "-C", str(lane), "rev-parse", "--absolute-git-dir"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        head = subprocess.run(
            ["git", "-C", str(lane), "rev-parse", "HEAD"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        (Path(gitdir) / "lane-base").write_text(head + "\n")
    (main / "out/runs/lanes" / name).mkdir(parents=True)
    return lane


def commit_in(lane, name="work"):
    (lane / name).write_text("x")
    git(lane, "add", name)
    git(lane, "commit", "-q", "-m", name)


def merge_into_origin(main, lane_name):
    git(main, "merge", "-q", "--no-ff", "-m", "Merge PR", f"lane/{lane_name}")
    git(main, "push", "-q", "origin", "HEAD:main")


def prune(
    main, *names, dry=False, extra=(), cwd=None, env=None, rc=0, scan_procs=False
):
    """scan_procs: look at running processes (slow: lsof and ps read them all)."""
    only = [a for n in names for a in ("--only", n)]
    args = ["bash", str(SCRIPT), *only, *extra, *(["--dry-run"] if dry else [])]
    out = subprocess.run(
        args,
        cwd=cwd or main,
        capture_output=True,
        text=True,
        env={
            **os.environ,
            "LANE_PRUNE_TEST": "1",
            **({} if scan_procs else {"LANE_PRUNE_NO_PROC_SCAN": "1"}),
            **(env or {}),
        },
    )
    assert out.returncode == rc, out.stderr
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
    assert "kept fresh: no commits of its own" in out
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


def test_pushed_commits_beyond_the_merged_branch_keep_the_lane(repo):
    lane = add_lane(repo, "pushed")
    commit_in(lane)
    merge_into_origin(repo, "pushed")
    git(lane, "push", "-q", "origin", "HEAD:refs/heads/lane/pushed")
    # Someone pushed one more commit to the branch after it was merged.
    other = repo.parent / "other"
    git(repo.parent, "clone", "-q", "-b", "lane/pushed", "origin.git", "other")
    commit_in(other, "extra")
    git(other, "push", "-q", "origin", "lane/pushed")
    git(repo, "fetch", "-q", "origin")
    out = prune(repo, "pushed")
    assert "kept pushed: unmerged commits on origin/lane/pushed" in out
    assert lane.exists()


def test_idle_lane_with_unmerged_local_commits_is_kept(repo):
    lane = add_lane(repo, "idle")
    commit_in(lane)
    out = prune(repo, "idle", extra=["--days", "0"])
    assert "kept idle: not merged into origin/main" in out
    assert lane.exists()


def test_lane_with_a_running_process_is_kept(repo):
    lane = add_lane(repo, "busy")
    commit_in(lane)
    merge_into_origin(repo, "busy")
    proc = subprocess.Popen(
        [sys.executable, "-c", "import time; time.sleep(60)"], cwd=lane
    )
    try:
        out = prune(repo, "busy", scan_procs=True)
    finally:
        proc.kill()
        proc.wait()
    assert f"kept busy: in use by pid {proc.pid}" in out
    assert lane.exists()


def test_fresh_lane_that_only_branched_is_kept_until_idle(repo):
    # `git switch -c` in the lane writes a reflog entry; it is still no work of its own.
    lane = add_lane(repo, "fresh")
    git(lane, "switch", "-q", "-c", "topic")
    assert "kept fresh: no commits of its own" in prune(repo, "fresh")
    assert lane.exists()
    assert "removed fresh" in prune(repo, "fresh", extra=["--days", "0"])
    assert not lane.exists()


def advance_main(main, name="newer"):
    """Another PR lands on main."""
    (main / name).write_text("x")
    git(main, "add", name)
    git(main, "commit", "-q", "-m", name)
    git(main, "push", "-q", "origin", "HEAD:main")


def test_lane_fast_forwarded_to_newer_main_follows_the_idle_rule(repo):
    lane = add_lane(repo, "ff")
    advance_main(repo)
    git(lane, "merge", "-q", "--ff-only", "main")
    assert "kept ff: no commits of its own" in prune(repo, "ff")
    assert lane.exists()


def test_lane_that_merged_main_into_itself_follows_the_idle_rule(repo):
    lane = add_lane(repo, "mm")
    advance_main(repo)
    git(lane, "merge", "-q", "--no-ff", "-m", "refresh", "main")
    merge_into_origin(
        repo, "mm"
    )  # the refresh merge reaches main, still no work of its own
    assert "kept mm: no commits of its own" in prune(repo, "mm")
    assert lane.exists()


def test_lane_refreshed_from_main_after_another_pr_follows_the_idle_rule(repo):
    lane = add_lane(repo, "fresh")
    other = add_lane(repo, "other")
    commit_in(other)
    merge_into_origin(repo, "other")
    git(lane, "fetch", "-q", "origin", "main")
    git(lane, "merge", "-q", "--no-ff", "-m", "refresh", "origin/main")
    merge_into_origin(repo, "fresh")
    assert "kept fresh: no commits of its own" in prune(repo, "fresh")
    assert lane.exists()


def test_lane_without_base_file_follows_the_idle_rule(repo):
    lane = add_lane(repo, "old", base_file=False)
    commit_in(lane)
    merge_into_origin(repo, "old")
    assert "kept old: no commits of its own" in prune(repo, "old")
    assert lane.exists()
    assert "removed old" in prune(repo, "old", extra=["--days", "0"])


def test_untracked_file_keeps_a_merged_lane(repo):
    lane = add_lane(repo, "u")
    commit_in(lane)
    merge_into_origin(repo, "u")
    (lane / "notes.txt").write_text("x")
    assert "kept u: uncommitted or untracked files" in prune(repo, "u")
    assert lane.exists()


def merged_lane(repo, name):
    lane = add_lane(repo, name)
    commit_in(lane)
    merge_into_origin(repo, name)
    return lane


def test_lane_holding_the_pruners_cwd_is_refused(repo):
    lane = merged_lane(repo, "mine")
    out = prune(repo, "mine", cwd=lane, scan_procs=True)
    assert "kept mine: the pruner runs inside this lane" in out
    assert lane.exists()


def test_lane_that_is_cwd_of_an_ancestor_process_is_refused(repo):
    lane = merged_lane(repo, "parent")
    # The outer shell stays in the lane; only the inner one changes directory.
    cmd = f"bash -c 'cd {repo} && bash {SCRIPT} --only parent'; true"
    out = subprocess.run(
        ["bash", "-c", cmd], cwd=lane, capture_output=True, text=True, check=True
    ).stdout
    assert "kept parent: the pruner runs inside this lane" in out
    assert lane.exists()


@pytest.fixture
def herdr(tmp_path):
    """Fake herdr-app and hc on PATH; terminals are described by the test."""
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    state = tmp_path / "herdr"
    state.mkdir()
    (bin_dir / "herdr-app").write_text(
        f"""#!/usr/bin/env bash
if [[ $1 == ls ]]; then cat {state}/ls.json; exit 0; fi
if [[ $1 == do ]]; then
  echo "$@" >> {state}/closed
  if [[ -e {state}/close-fails ]]; then exit 1; fi
  exit 0
fi
"""
    )
    (bin_dir / "hc").write_text(
        f"""#!/usr/bin/env bash
[[ $1 == get && -e {state}/$2.json ]] && cat {state}/$2.json || exit 1
"""
    )
    for f in bin_dir.iterdir():
        f.chmod(0o755)

    class Herdr:
        env = {"PATH": f"{bin_dir}:{os.environ['PATH']}"}
        closed = state / "closed"

        def space(self, folder, terminals):
            spaces = [
                {
                    "id": "sp1",
                    "folder": str(folder),
                    "machine": None,
                    "tabs": [{"terminals": terminals}],
                }
            ]
            (state / "ls.json").write_text(json.dumps({"spaces": spaces}))

        def foreground(self, terminal, name, pid):
            (state / f"{terminal}.json").write_text(
                json.dumps({"foreground": {"name": name, "pid": pid}})
            )

        def fail_close(self):
            (state / "close-fails").write_text("")

    return Herdr()


def term(tid, app=None):
    return {"terminal": tid, "app": app, "status": None, "sub_agents": []}


def start(script):
    return subprocess.Popen(
        ["bash", "-c", script],
        stdin=subprocess.PIPE,
        stdout=subprocess.DEVNULL,
        start_new_session=True,
    )


def stop(proc):
    os.killpg(proc.pid, 9)
    proc.wait()


def test_idle_shell_space_is_closed_with_the_lane(repo, herdr):
    lane = merged_lane(repo, "done")
    idle = start("read x")
    try:
        herdr.space(lane, [term("t1")])
        herdr.foreground("t1", "zsh", idle.pid)
        out = prune(repo, "done", env=herdr.env)
    finally:
        stop(idle)
    assert "removed done" in out
    assert "space.close" in herdr.closed.read_text()


def test_shell_with_a_child_process_keeps_the_lane(repo, herdr):
    lane = merged_lane(repo, "busy")
    busy = start("sleep 60; true")
    try:
        herdr.space(lane, [term("t1")])
        herdr.foreground("t1", "bash", busy.pid)
        out = prune(repo, "busy", env=herdr.env)
    finally:
        stop(busy)
    assert (
        "kept busy: in use: Herdr terminal t1 has a shell with a running child" in out
    )
    assert lane.exists() and not herdr.closed.exists()


@pytest.mark.parametrize("fg", ["claude", "cargo", "vim"])
def test_non_shell_foreground_keeps_the_lane(repo, herdr, fg):
    lane = merged_lane(repo, "prog")
    herdr.space(lane, [term("t1")])
    herdr.foreground("t1", fg, 1)
    out = prune(repo, "prog", env=herdr.env)
    assert f"kept prog: in use: Herdr terminal t1 runs {fg}" in out
    assert lane.exists() and not herdr.closed.exists()


def test_agent_terminal_keeps_the_lane(repo, herdr):
    lane = merged_lane(repo, "agent")
    herdr.space(lane, [term("t1", app="claude-code")])
    out = prune(repo, "agent", env=herdr.env)
    assert "kept agent: in use: Herdr terminal t1 runs claude-code" in out
    assert lane.exists()


def test_unclassifiable_terminal_keeps_the_lane(repo, herdr):
    lane = merged_lane(repo, "unk")
    herdr.space(lane, [term("t9")])  # hc knows nothing about t9
    out = prune(repo, "unk", env=herdr.env)
    assert "open Herdr space; close it to let prune remove the lane" in out
    assert lane.exists() and not herdr.closed.exists()


def test_failed_space_close_warns_and_fails_the_run(repo, herdr):
    lane = merged_lane(repo, "stuck")
    herdr.space(lane, [])
    herdr.fail_close()
    out = prune(repo, "stuck", env=herdr.env, rc=1)
    assert "WARNING: could not close Herdr space sp1" in out
    assert "removed stuck" in out
    assert not lane.exists()


def test_failing_herdr_app_keeps_the_lane(repo, herdr, tmp_path):
    lane = merged_lane(repo, "unsure")
    (tmp_path / "bin/herdr-app").write_text("#!/usr/bin/env bash\nexit 1\n")
    out = prune(repo, "unsure", env=herdr.env)
    assert "kept unsure: Herdr state unknown" in out
    assert lane.exists()


def test_real_prune_refuses_the_test_only_scan_switch(repo):
    lane = merged_lane(repo, "guard")
    out = subprocess.run(
        ["bash", str(SCRIPT), "--only", "guard"],
        cwd=repo,
        capture_output=True,
        text=True,
        env={**os.environ, "LANE_PRUNE_NO_PROC_SCAN": "1", "LANE_PRUNE_TEST": ""},
    )
    assert out.returncode == 2 and "tests only" in out.stderr
    assert lane.exists()


def test_failed_fetch_removes_nothing(repo):
    lane = merged_lane(repo, "nofetch")
    git(repo, "remote", "set-url", "origin", str(repo.parent / "missing.git"))
    out = subprocess.run(
        ["bash", str(SCRIPT), "--only", "nofetch"],
        cwd=repo,
        capture_output=True,
        text=True,
        env={**os.environ, "LANE_PRUNE_NO_PROC_SCAN": "1", "LANE_PRUNE_TEST": "1"},
    )
    assert out.returncode == 1
    assert "git fetch origin failed; nothing removed" in out.stderr
    assert lane.exists()
