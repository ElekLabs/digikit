"""Slot logic of benchlock over a temp lock dir.

Holders are subprocesses: a holder exports its marker to its own process environment, so
several holders in one test process would nest under each other.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time

import pytest

from tools.devtools import benchlock

HOLDER = """
import sys, time
from pathlib import Path
from tools.devtools import benchlock
mode, label, release = sys.argv[1:4]
with benchlock.hold(mode, label):
    print("in", flush=True)
    while not (Path(release) / label).exists() and not (Path(release) / "all").exists():
        time.sleep(0.01)
"""


@pytest.fixture(autouse=True)
def env(tmp_path, monkeypatch):
    monkeypatch.setenv("BENCHLOCK_PATH", str(tmp_path / "lock"))
    monkeypatch.setenv(benchlock.SLOTS_ENV, "2")
    for k in ("BENCHLOCK", benchlock.SLOT_ENV, benchlock.HOLDER_ENV):
        monkeypatch.delenv(k, raising=False)
    monkeypatch.setattr(benchlock, "POLL_S", 0.01)


@pytest.fixture
def jobs(tmp_path):
    started: list[subprocess.Popen] = []
    release = tmp_path / "release"
    release.mkdir()

    def start(mode: str, label: str) -> subprocess.Popen:
        p = subprocess.Popen(
            [sys.executable, "-c", HOLDER, mode, label, str(release)],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        started.append(p)
        return p

    yield start
    (release / "all").touch()
    for p in started:
        p.wait(10)


def admitted(p: subprocess.Popen) -> bool:
    assert p.stdout is not None
    return p.stdout.readline().strip() == "in"


def labels() -> list[str]:
    return [i["label"] for i in benchlock.holders()]


def until(cond, what: str) -> None:
    end = time.monotonic() + 10
    while not cond() and time.monotonic() < end:
        time.sleep(0.01)
    assert cond(), what


def queued(n: int) -> None:
    until(lambda: len(benchlock.waiters()) == n, f"{n} queued")


def test_n_admitted_and_next_waits(jobs, tmp_path) -> None:
    a, b = jobs("shared", "a"), jobs("shared", "b")
    assert admitted(a) and admitted(b)
    c = jobs("shared", "c")
    queued(1)
    time.sleep(0.2)
    assert sorted(labels()) == ["a", "b"] and len(benchlock.waiters()) == 1
    (tmp_path / "release" / "all").touch()
    assert admitted(c)


def test_fifo_order(jobs, tmp_path) -> None:
    a, b = jobs("shared", "a"), jobs("shared", "b")
    assert admitted(a) and admitted(b)
    waiting = []
    for k, name in enumerate("cde", 1):
        waiting.append(jobs("shared", name))
        queued(k)
    for name, p in zip("cde", waiting, strict=True):
        # Free one slot: only the queue head enters, never a later arrival.
        (
            tmp_path / "release" / ("a" if name == "c" else "b" if name == "d" else "c")
        ).touch()
        assert admitted(p)
        assert not [i for i in labels() if i in "cde" and i > name]


def test_nested_acquire_takes_no_slot() -> None:
    with benchlock.hold("shared", "outer"), benchlock.hold("shared", "inner"):
        assert labels() == ["outer"]
    assert os.environ.get(benchlock.SLOT_ENV) is None
    assert benchlock.holders() == []


def test_marker_in_child_takes_no_slot(jobs) -> None:
    code = (
        "from tools.devtools import benchlock\n"
        "with benchlock.hold('shared','child', timeout=1): print('ok')\n"
    )
    a, b = jobs("shared", "a"), jobs("shared", "b")
    assert admitted(a) and admitted(b)
    free = subprocess.run([sys.executable, "-c", code], capture_output=True)
    assert free.returncode != 0  # both slots full: it times out
    marked = os.environ | {
        benchlock.SLOT_ENV: "held",
        benchlock.HOLDER_ENV: str(os.getpid()),
    }
    held = subprocess.run([sys.executable, "-c", code], env=marked, capture_output=True)
    assert held.stdout.strip() == b"ok"


def test_exclusive_waits_for_all_and_blocks_new_shared(jobs, tmp_path) -> None:
    a = jobs("shared", "a")
    assert admitted(a)
    x = jobs("exclusive", "x")
    queued(1)
    s = jobs("shared", "s")  # a slot is free, but x is ahead of it
    queued(2)
    time.sleep(0.2)
    assert labels() == ["a"]
    (tmp_path / "release" / "all").touch()
    assert admitted(x)
    assert admitted(s)


def test_dead_holder_slot_is_reclaimed() -> None:
    proc = subprocess.Popen([sys.executable, "-c", "pass"])
    proc.wait()
    sdir = benchlock._sidecar_dir(benchlock.lock_path())
    sdir.mkdir(parents=True)
    for n in range(2):  # both slots held by a dead pid
        (sdir / f"{proc.pid}.{n}.json").write_text(
            json.dumps({"pid": proc.pid, "mode": "shared", "label": "dead", "start": 0})
        )
    with benchlock.hold("shared", "live", timeout=2):
        assert labels() == ["live"]


def test_timeout_leaves_no_ticket(jobs) -> None:
    a, b = jobs("shared", "a"), jobs("shared", "b")
    assert admitted(a) and admitted(b)
    with (
        pytest.raises(benchlock.LockTimeout),
        benchlock.hold("shared", "late", timeout=0.1),
    ):
        pass
    assert benchlock.waiters() == []
