"""The wait for MODULES that the Python upload tools use.

The header of a .dkm is read by the one decoder, in Rust (`patchkit decode --json`, tools/device/dkneeds.py `header_of`); this file decodes nothing.
The install, list and delete of run-time modules are the workbench's code (packages/workbench-core/src/modules/dktransfer.ts), driven from the
command line by `mise run transfer` (tools/devtools/wb_transfer.mjs)."""

from __future__ import annotations

from collections.abc import Callable

from tools.device import dkupload as D


class TransferError(RuntimeError):
    pass


# ---- the repo's modules ---------------------------------------------------------------------------------------------------------


def wait_loaded(
    up: D.Uploader,
    names: list[str],
    sleep: Callable[[float], None],
    now: Callable[[], float],
    timeout_s: float = 60.0,
    paths: list[str] | None = None,
) -> list[str]:
    """Poll MODULES until every name is listed; returns the loaded names. Raises TransferError at the timeout, saying what is
    wrong when it can tell: files that are not on the card after the restart (the restart lost the card's writes), or on the card
    but not loaded (see the log)."""
    end = now() + timeout_s
    got: list[str] = []
    while True:
        try:
            got = [m["name"] for m in up.modules()["modules"]]
        except (TimeoutError, D.UploadError):
            got = []
        if all(n in got for n in names):
            return got
        if now() >= end:
            miss = [n for n in names if n not in got]
            why = "see the log: dk:log"
            try:
                on_card = {p for p, _, _ in up.ls()}
                lost = [p for p in paths or [] if p not in on_card]
                if lost:
                    why = (
                        f"the card no longer holds {', '.join(lost)}: the restart lost the card's writes "
                        "(an emulator started without a card file needs the soft-reset fix)"
                    )
                elif paths:
                    why = "the files are on the card but did not load: see the log, dk:log"
            except (TimeoutError, D.UploadError):
                pass
            raise TransferError(
                f"MODULES does not list {', '.join(miss)} after the restart ({why})"
            )
        sleep(0.5)
