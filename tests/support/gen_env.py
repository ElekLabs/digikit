"""Environment of a forced SHARC gen dir, which the merge gate sets and unit tests must not inherit."""

import os

GEN_DIR_PREFIX = "SHARC_GEN_DIR"


def clear_forced_gen_dirs(monkeypatch):
    """Remove SHARC_GEN_DIR and every per-device SHARC_GEN_DIR_<DEV> from the environment."""
    for name in [n for n in os.environ if n.startswith(GEN_DIR_PREFIX)]:
        monkeypatch.delenv(name)
