"""Decision logic of the heavy-run slots: admission order, gate priority, crashed holders, slot count.

Records and pids are injected; no process runs and no clock is read.
"""

from __future__ import annotations

import json

import pytest

from tools.devtools import benchlock, heavy_admission


def rec(name: str, mode: str = "heavy", gate: bool = False, pid: int = 1) -> dict:
    return {"_file": f"/q/{name}", "mode": mode, "gate": gate, "pid": pid}


@pytest.fixture(autouse=True)
def two_slots(monkeypatch):
    monkeypatch.setenv(heavy_admission.SLOTS_ENV, "2")


def test_slot_count_default_and_env(monkeypatch):
    assert heavy_admission.slots() == 2
    monkeypatch.delenv(heavy_admission.SLOTS_ENV)
    assert heavy_admission.slots() == heavy_admission.DEFAULT_SLOTS


def test_admits_in_arrival_order_up_to_the_cap():
    queue = [rec("1"), rec("2"), rec("3")]
    held: list[dict] = []
    assert heavy_admission.admissible(held, queue, "1")
    assert not heavy_admission.admissible(held, queue, "2")  # not first
    held = [rec("h1"), rec("h2")]
    assert not heavy_admission.admissible(held, queue, "1")  # no free slot


def test_gate_goes_first_and_takes_one_slot_above_the_cap():
    queue = [rec("1"), rec("2", gate=True)]
    held = [rec("h1"), rec("h2")]
    assert heavy_admission.admissible(held, queue, "2")
    assert not heavy_admission.admissible(held, queue, "1")
    assert not heavy_admission.admissible(held + [rec("h3")], queue, "2")


def test_builds_are_not_counted_and_not_blocked():
    held = [rec("b1", "shared"), rec("b2", "exclusive"), rec("h1")]
    queue = [rec("1")]
    assert heavy_admission.admissible(held, queue, "1")
    # a heavy ticket at the head never blocks a build, and heavy holders never fill its slots
    build_queue = [rec("1"), rec("2", "shared")]
    assert benchlock._admissible("shared", [rec("h1"), rec("h2")], build_queue, "2")
    assert benchlock._admissible("exclusive", [rec("h1")], [rec("2", "exclusive")], "2")


def test_ahead_counts_waiters_before_and_holders_over_the_cap():
    queue = [rec("1"), rec("2"), rec("3")]
    held = [rec("h1"), rec("h2")]
    assert [heavy_admission.ahead(held, queue, t) for t in "123"] == [1, 2, 3]
    assert heavy_admission.ahead([rec("h1")], queue, "1") == 0


def test_crashed_holder_frees_its_slot(tmp_path, monkeypatch):
    side = tmp_path / "lock.d"
    side.mkdir()
    for pid in (101, 102):
        (side / f"{pid}.0.json").write_text(
            json.dumps({"pid": pid, "mode": "heavy", "label": "x", "start": 0})
        )
    alive = {101, 102}
    monkeypatch.setattr(benchlock, "_alive", lambda pid: pid in alive)
    lock = tmp_path / "lock"
    queue = [rec("1")]
    assert not heavy_admission.admissible(benchlock.holders(lock), queue, "1")
    alive.discard(102)  # the holder crashed
    held = benchlock.holders(lock)
    assert len(held) == 1
    assert heavy_admission.admissible(held, queue, "1")
    assert not (side / "102.0.json").exists()
