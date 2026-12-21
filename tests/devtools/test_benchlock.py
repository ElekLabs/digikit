"""Slot logic of benchlock over a temp lock dir.

Holders are subprocesses: a holder exports its marker to its own process environment, so
several holders in one test process would nest under each other.
"""

from __future__ import annotations

import fcntl
import json
import os
import subprocess
import sys
import threading
import time

import pytest

from tools.devtools import benchlock, qos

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
    for k in (
        "BENCHLOCK",
        benchlock.SLOT_ENV,
        benchlock.HOLDER_ENV,
        benchlock.LOCK_ENV,
    ):
        monkeypatch.delenv(k, raising=False)
    monkeypatch.setattr(benchlock, "POLL_S", 0.01)
    # Holders are subprocesses: the env gives them the same gate state, not the real merge slot.
    monkeypatch.setenv(qos.GATE_ENV, "0")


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
    queued(1)  # a ticket still present means c was not admitted
    assert sorted(labels()) == ["a", "b"]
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


def waits(tmp_path) -> list[dict]:
    file = tmp_path / "lock.waits.jsonl"
    return (
        [json.loads(line) for line in file.read_text().splitlines()]
        if file.exists()
        else []
    )


def test_finished_hold_records_its_wait(tmp_path) -> None:
    with benchlock.hold("shared", "build a"):
        assert waits(tmp_path) == []
    (record,) = waits(tmp_path)
    assert record["mode"] == "shared" and record["label"] == "build a"
    assert record["waited_s"] >= 0 and record["held_s"] >= 0


def test_nested_hold_records_no_wait(tmp_path) -> None:
    with benchlock.hold("shared", "outer"), benchlock.hold("shared", "inner"):
        pass
    assert [r["label"] for r in waits(tmp_path)] == ["outer"]


def test_hold_that_raises_still_records_its_wait(tmp_path) -> None:
    with pytest.raises(RuntimeError), benchlock.hold("shared", "boom"):
        raise RuntimeError
    assert [r["label"] for r in waits(tmp_path)] == ["boom"]


def test_unwritable_waits_file_does_not_fail_the_hold(tmp_path) -> None:
    (tmp_path / "lock.waits.jsonl").mkdir()  # a directory: appending fails
    with benchlock.hold("shared", "ok") as h:
        assert h.label == "ok"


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
        benchlock.LOCK_ENV: str(benchlock.lock_path().resolve()),
    }
    held = subprocess.run([sys.executable, "-c", code], env=marked, capture_output=True)
    assert held.stdout.strip() == b"ok"


def test_exclusive_waits_for_all_and_blocks_new_shared(jobs, tmp_path) -> None:
    a = jobs("shared", "a")
    assert admitted(a)
    x = jobs("exclusive", "x")
    queued(1)
    s = jobs("shared", "s")  # a slot is free, but x is ahead of it
    queued(2)  # both tickets present: neither x nor s was admitted
    assert labels() == ["a"]
    (tmp_path / "release" / "all").touch()
    assert admitted(x)
    assert admitted(s)


def sidecar(directory, name: str, info: dict) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    (directory / name).write_text(json.dumps(info))


def test_old_exclusive_holder_blocks_new_shared() -> None:
    # The earlier protocol: LOCK_EX on the lock file, no sidecar.
    lock = benchlock.lock_path()
    lock.parent.mkdir(parents=True, exist_ok=True)
    with open(lock, "a+") as old:
        fcntl.flock(old, fcntl.LOCK_EX)
        with (
            pytest.raises(benchlock.LockTimeout),
            benchlock.hold("shared", "new", timeout=0.2),
        ):
            pass
        assert benchlock.waiters() == []
    with benchlock.hold("shared", "new", timeout=2):
        assert labels() == ["new"]


def test_old_shared_holder_blocks_new_exclusive_but_not_new_shared() -> None:
    lock = benchlock.lock_path()
    lock.parent.mkdir(parents=True, exist_ok=True)
    with open(lock, "a+") as old:
        fcntl.flock(old, fcntl.LOCK_SH)
        with benchlock.hold("shared", "new", timeout=2):
            assert labels() == ["new"]
        with (
            pytest.raises(benchlock.LockTimeout),
            benchlock.hold("exclusive", "x", timeout=0.2),
        ):
            pass
    with benchlock.hold("exclusive", "x", timeout=2):
        assert labels() == ["x"]


def test_new_holder_takes_the_old_lock_file() -> None:
    lock = benchlock.lock_path()
    with benchlock.hold("shared", "new"), open(lock, "a+") as old:
        with pytest.raises(BlockingIOError):  # an old exclusive acquirer waits
            fcntl.flock(old, fcntl.LOCK_EX | fcntl.LOCK_NB)
        fcntl.flock(old, fcntl.LOCK_SH | fcntl.LOCK_NB)  # an old shared one enters


def test_gate_held_by_old_waiter_honours_timeout() -> None:
    gate = benchlock._gate_path(benchlock.lock_path())
    gate.parent.mkdir(parents=True, exist_ok=True)
    with open(gate, "a+") as old:
        fcntl.flock(old, fcntl.LOCK_EX)
        with (
            pytest.raises(benchlock.LockTimeout),
            benchlock.hold("shared", "new", timeout=0.2),
        ):
            pass


def test_exclusive_inside_held_slot_fails_fast() -> None:
    with benchlock.hold("shared", "outer"):
        with (
            pytest.raises(benchlock.NestedExclusive, match="outer"),
            benchlock.hold("exclusive", "inner", timeout=5),
        ):
            pass
        assert labels() == ["outer"]
    assert os.environ.get(benchlock.SLOT_ENV) is None


def test_marker_of_another_lock_is_not_nested(tmp_path) -> None:
    other = tmp_path / "other"
    with benchlock.hold("shared", "outer", path=tmp_path / "a"):
        with benchlock.hold("exclusive", "inner", timeout=2, path=other):
            assert [h["label"] for h in benchlock.holders(other)] == ["inner"]
        with (
            pytest.raises(benchlock.NestedExclusive),
            benchlock.hold("exclusive", "same", timeout=2, path=tmp_path / "a"),
        ):
            pass


def test_exclusive_with_dead_outer_marker_is_a_normal_acquire(monkeypatch) -> None:
    dead = subprocess.Popen([sys.executable, "-c", "pass"])
    dead.wait()
    monkeypatch.setenv(benchlock.SLOT_ENV, "held")
    monkeypatch.setenv(benchlock.HOLDER_ENV, str(dead.pid))
    monkeypatch.setenv(benchlock.LOCK_ENV, str(benchlock.lock_path().resolve()))
    with benchlock.hold("exclusive", "x", timeout=2):
        assert labels() == ["x"]


def test_threads_share_one_marker_cleared_by_the_last_release() -> None:
    entered, release = [threading.Event(), threading.Event()], threading.Event()
    done = threading.Barrier(3)

    def worker(k: int) -> None:
        with benchlock.hold("shared", f"t{k}", timeout=5):
            entered[k].set()
            release.wait(10)
        done.wait(10)

    threads = [threading.Thread(target=worker, args=(k,)) for k in range(2)]
    for t in threads:
        t.start()
    for e in entered:
        assert e.wait(10)
    assert os.environ[benchlock.SLOT_ENV] == "held"
    release.set()
    done.wait(10)
    for t in threads:
        t.join(10)
    assert os.environ.get(benchlock.SLOT_ENV) is None
    assert os.environ.get(benchlock.HOLDER_ENV) is None
    assert benchlock.holders() == []


def test_thread_nested_under_other_thread_keeps_marker_until_both_leave() -> None:
    outer_in, inner_in = threading.Event(), threading.Event()
    outer_out, inner_out = threading.Event(), threading.Event()

    def outer() -> None:
        with benchlock.hold("shared", "outer"):
            outer_in.set()
            outer_out.wait(10)

    def inner() -> None:
        with benchlock.hold("shared", "inner"):  # nested under the other thread
            inner_in.set()
            inner_out.wait(10)

    a = threading.Thread(target=outer)
    a.start()
    assert outer_in.wait(10)
    b = threading.Thread(target=inner)
    b.start()
    assert inner_in.wait(10)
    assert labels() == ["outer"]
    outer_out.set()
    a.join(10)
    assert os.environ[benchlock.SLOT_ENV] == "held"  # the inner holder still runs
    inner_out.set()
    b.join(10)
    assert os.environ.get(benchlock.SLOT_ENV) is None


def test_pid_with_another_start_time_is_dead() -> None:
    sdir = benchlock._sidecar_dir(benchlock.lock_path())
    real = benchlock._start_time(os.getpid())
    assert real
    base = {"pid": os.getpid(), "mode": "shared", "label": "x", "start": 0}
    sidecar(sdir, "a.json", base | {"pstart": real})
    sidecar(sdir, "b.json", base | {"pstart": real + "-reused", "label": "reused"})
    assert [i["label"] for i in benchlock.holders()] == ["x"]
    assert not (sdir / "b.json").exists()


def test_outer_marker_with_another_start_time_is_dead(monkeypatch) -> None:
    monkeypatch.setenv(benchlock.SLOT_ENV, "held")
    monkeypatch.setenv(benchlock.HOLDER_ENV, f"{os.getpid()}:not-my-start")
    with benchlock.hold("exclusive", "x", timeout=2):
        assert labels() == ["x"]


def test_old_unparsable_file_is_removed_young_one_kept() -> None:
    sdir = benchlock._sidecar_dir(benchlock.lock_path())
    sdir.mkdir(parents=True)
    old, young = sdir / "old.json", sdir / "young.json"
    old.write_text("{")
    young.write_text("{")
    past = time.time() - benchlock.STALE_FILE_S - 5
    os.utime(old, (past, past))
    assert benchlock.holders() == []
    assert not old.exists() and young.exists()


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


def _t(name: str, gate: bool = False) -> dict:
    return {"_file": f"/q/{name}.json", "gate": gate}


def _names(queue: list[dict]) -> list[str]:
    return [t["_file"].rsplit("/", 1)[1][:-5] for t in queue]


def test_gate_waiter_goes_ahead_of_ordinary_waiters():
    queue = [_t("1"), _t("2"), _t("3", gate=True)]
    assert _names(benchlock.queue_order(queue)) == ["3", "1", "2"]


def test_ordinary_waiters_stay_fifo():
    queue = [_t("1"), _t("2"), _t("3")]
    assert _names(benchlock.queue_order(queue)) == ["1", "2", "3"]


def test_no_gate_flag_is_plain_fifo():
    queue = [{"_file": "/q/1.json"}, {"_file": "/q/2.json"}]
    assert _names(benchlock.queue_order(queue)) == ["1", "2"]


def test_gate_takes_the_reserved_slot_when_the_cap_is_full():
    held = [{"mode": "shared"}, {"mode": "shared"}]  # SLOTS is 2
    queue = [_t("1"), _t("2", gate=True)]
    assert benchlock._admissible("shared", held, queue, "2.json")
    assert not benchlock._admissible("shared", held, queue, "1.json")
    assert not benchlock._admissible(
        "shared", held + [{"mode": "shared"}], queue, "2.json"
    )


def test_ordinary_waiter_keeps_the_cap():
    held = [{"mode": "shared"}, {"mode": "shared"}]
    assert not benchlock._admissible("shared", held, [_t("1")], "1.json")


def test_emulator_holders_take_no_counted_slot():
    held = [{"mode": "emulator"}] * 5 + [{"mode": "shared"}]  # SLOTS is 2
    assert benchlock._admissible("shared", held, [_t("1")], "1.json")
    assert not benchlock._admissible("exclusive", held, [_t("1")], "1.json")


def test_emulator_task_yields_to_an_exclusive_holder_or_waiter():
    shared, excl = {"mode": "shared"}, {"mode": "exclusive"}
    assert benchlock._emulator_admissible([shared, shared, shared], [shared])
    assert not benchlock._emulator_admissible([excl], [])
    assert not benchlock._emulator_admissible([shared], [excl])


def test_exclusive_waits_for_an_emulator_task_and_emulators_wait_for_it(
    jobs, tmp_path
) -> None:
    e1 = jobs("emulator", "e1")
    assert admitted(e1)
    e2 = jobs("emulator", "e2")  # no counted slot: any number run together
    assert admitted(e2)
    x = jobs("exclusive", "x")
    queued(1)
    assert sorted(labels()) == ["e1", "e2"]
    e3 = jobs("emulator", "e3")  # an exclusive waiter is ahead of it
    time.sleep(0.2)
    assert sorted(labels()) == ["e1", "e2"]
    (tmp_path / "release" / "e1").touch()
    (tmp_path / "release" / "e2").touch()
    assert admitted(x)
    assert labels() == ["x"]
    (tmp_path / "release" / "all").touch()
    assert admitted(e3)
