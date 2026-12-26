"""DT2 FX analysis configuration."""

from __future__ import annotations

import pytest

from tools.emulator import fxcheck


def test_configure_round_trip() -> None:
    dn2 = (fxcheck.F0, fxcheck.SND_PEEK, fxcheck.BR_IDX, fxcheck.SCENARIO_FILES)
    try:
        fxcheck.configure("dt2")
    finally:
        fxcheck.configure("dn2")
    now = (fxcheck.F0, fxcheck.SND_PEEK, fxcheck.BR_IDX, fxcheck.SCENARIO_FILES)
    assert now == dn2
    with pytest.raises(ValueError):
        fxcheck.configure("dx7")
