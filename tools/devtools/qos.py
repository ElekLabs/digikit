"""Background-QoS prefix for a heavy command (tools/nx/qos.mjs is the one owner of the decision).

    subprocess.run([*qos.prefix(), "cargo", "build", ...])

The prefix is `taskpolicy -b env DIGI_QOS=background` on macOS for work that is not the merge gate, else empty (docs/TESTING.md
"CPU budget of the gate"). Only builds go behind it: a demoted `cargo run` would run the emulator on the efficiency cores too.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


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


def is_gate(cwd: str | os.PathLike[str] | None = None) -> bool:
    """Whether this lane holds the merge slot (benchlock queues it first); False without node."""
    node = shutil.which("node")
    if node is None:
        return False
    done = subprocess.run(
        [node, str(ROOT / "tools" / "nx" / "qos.mjs"), "--gate"],
        cwd=cwd or os.getcwd(),
        capture_output=True,
        check=False,
    )
    return done.returncode == 0
