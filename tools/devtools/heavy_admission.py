"""Admission decisions of the heavy-run slots (the "heavy" mode of tools/devtools/benchlock.py).

A heavy run is a whole device or integration run (the Nx launcher wraps it): at most N hold a slot at
once machine-wide (N = DIGI_HEAVY_SLOTS, default DEFAULT_SLOTS) and the rest queue. Heavy holders and
tickets are a class of their own: they never count against the build slots, and a heavy waiter at
the head of the queue never blocks a build, so the builds a heavy run starts cannot deadlock on it.
Pure functions over the sidecar and ticket records; benchlock owns the files, the clock and the pids.
"""

from __future__ import annotations

import os
from pathlib import Path

DEFAULT_SLOTS = 3
SLOTS_ENV = "DIGI_HEAVY_SLOTS"
MODE = "heavy"


def slots() -> int:
    """The heavy slot count: DIGI_HEAVY_SLOTS, else DEFAULT_SLOTS."""
    try:
        return max(1, int(os.environ[SLOTS_ENV]))
    except (KeyError, ValueError):
        return DEFAULT_SLOTS


def is_heavy(info: dict) -> bool:
    return info.get("mode") == MODE


def heavy_only(infos: list[dict]) -> list[dict]:
    return [i for i in infos if is_heavy(i)]


def without_heavy(infos: list[dict]) -> list[dict]:
    """What the build modes see: heavy holders and tickets are not theirs."""
    return [i for i in infos if not is_heavy(i)]


def gate_first(queue: list[dict]) -> list[dict]:
    """The one serving rule of every queue: the merge gate's lane first, then first in, first out (a stable sort)."""
    return sorted(queue, key=lambda t: not t.get("gate"))


def serving_order(queue: list[dict]) -> list[dict]:
    """Heavy tickets in serving order."""
    return gate_first(heavy_only(queue))


def admissible(held: list[dict], queue: list[dict], ticket: str) -> bool:
    """Whether the ticket is first among heavy tickets and a heavy slot is free.

    The gate's lane may take one slot above the cap, so a merge gate never waits on lane work.
    """
    ordered = serving_order(queue)
    if not ordered or Path(ordered[0]["_file"]).name != ticket:
        return False
    cap = slots() + (1 if ordered[0].get("gate") else 0)
    return len(heavy_only(held)) < cap


def ahead(held: list[dict], queue: list[dict], ticket: str) -> int:
    """Runs that must finish before this ticket starts: the tickets before it plus the holders over the cap."""
    ordered = serving_order(queue)
    place = next(
        (k for k, t in enumerate(ordered) if Path(t["_file"]).name == ticket), 0
    )
    cap = slots() + (1 if ordered and ordered[place].get("gate") else 0)
    return place + max(0, len(heavy_only(held)) - cap + 1)
