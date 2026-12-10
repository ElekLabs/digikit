"""Utility-QoS prefix for a heavy command (tools/nx/qos.mjs is the one owner of the decision).

    subprocess.run([*qos.prefix(), "cargo", "build", ...])

The prefix is `taskpolicy -c utility env DIGI_QOS=background` on macOS for work that is not the merge gate, else empty (docs/TESTING.md
"CPU budget of the gate"). Only builds go behind it: a demoted `cargo run` would run the emulator at demoted priority too.
"""

from __future__ import annotations

import functools
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATE_ENV = "DIGI_IS_GATE"


def prefix(cwd: str | os.PathLike[str] | None = None) -> list[str]:
    """The words to put before a command; empty when the command runs as it is (or node is missing)."""
    # The marker or the opt-out decides without a node start (a nested build under a demoted run), as does another platform.
    if sys.platform != "darwin" or os.environ.get("DIGI_QOS") in ("full", "background"):
        return []
    node = shutil.which("node")
    if node is None:
        return []
    done = subprocess.run(
        [node, str(ROOT / "tools" / "nx" / "qos.mjs")],
        cwd=cwd or os.getcwd(),
        capture_output=True,
        text=True,
        check=False,
    )
    return done.stdout.split() if done.returncode == 0 else []


def _merge_slot_busy(cwd: Path) -> bool:
    """Whether merge-slot.json names a holder; plain file reads, so a free slot costs no process."""
    git = cwd
    while not (git / ".git").exists() and git != git.parent:
        git = git.parent
    dot = git / ".git"
    try:
        if dot.is_file():
            gitdir = (git / dot.read_text().split(":", 1)[1].strip()).resolve()
            commondir = gitdir / "commondir"
            common = (
                (gitdir / commondir.read_text().strip()).resolve()
                if commondir.exists()
                else gitdir
            )
        else:
            common = dot
        slot = json.loads((common / "merge-slot.json").read_text())
    except (OSError, ValueError, IndexError):
        return False
    return slot.get("holder") is not None and bool(slot.get("branch"))


@functools.cache
def _is_gate(cwd: str) -> bool:
    node = shutil.which("node")
    if node is None or not _merge_slot_busy(Path(cwd)):
        return False
    done = subprocess.run(
        [node, str(ROOT / "tools" / "nx" / "qos.mjs"), "--gate"],
        cwd=cwd,
        capture_output=True,
        check=False,
    )
    return done.returncode == 0


def is_gate(cwd: str | os.PathLike[str] | None = None) -> bool:
    """Whether this lane holds the merge slot (benchlock queues it first); False without node.

    Decided once per process and lane: the node decision of qos.mjs, asked only while a holder exists.
    DIGI_IS_GATE=0|1 overrides the decision (tests set it so they never read the real merge slot).
    """
    forced = os.environ.get(GATE_ENV)
    if forced in ("0", "1"):
        return forced == "1"
    return _is_gate(str(cwd or os.getcwd()))
