# core/digikit-menu

Adds **SETTINGS > DIGIKIT** (the ninth row, after SYSTEM). Written in C on `<dk/platform/ui.h>` (`sdk/include/dk/platform/ui.h`) and the design system's components. It is **part of the system package** (`digikit/system.dksp` on the card), not of the flashed image: `patchkit syspkg build --part` links its object into the package, which defines the `dkrt_*` and `dk_ui_*` symbols it calls (`runtime/core/src/rs/src/package/menu_link.rs`). With no package (a core-only boot) there is no DIGIKIT row. Emulator only: nothing here has run on a device.

The DIGIKIT menu has the rows ABOUT, HEALTH, MEMORY, and MODULES (a safe-mode row `SAFE: <reason>` comes first in safe mode). There is no DEBUG row: the debug log is on while `digikit/debug` is loaded. The check mark of a MODULES row is the only on/off of a module (there is no REMOTE switch).

Every screen of the menu is a view of our own on the design system's components; only a module's SETTINGS page is a firmware list. The rows and words are decided in Rust (`runtime/core/menu-list`, `dkrt-menu-list`, linked into the system package and declared in `src/dkm_*.h`; no runtime ABI export); the C makes the runtime calls, asks the questions and draws.

- **DIGIKIT** (`root_screen.c`): the logo under the title, the rows beside it. In safe mode the reason is a fifth row and the settings list's scroll bar shows.
- **MODULES** (`browser_view.c`, `browser_screen.c`): one row per `.dkm` file of the +Drive module store (`digikit/modules/`, [docs/design/digikit-store.md](../../../docs/design/digikit-store.md)), up to 128 (`DKRT_SCAN_MAX`), in name order. The store's list stops at 128 files of any kind under `digikit/modules/` (it cannot filter by name) and says no total, so when it came back full, or a read error ended it, the bar at the foot says `MAY NOT SHOW ALL` and ABOUT names no module as missing. The module under the cursor is a tall block with its status word, kind and name; the others are rows with a check mark and a kind tag. With no row it says why (`NO MODULES ON CARD`, `NO STORE`, `STORE READ ERROR`, `BAD STORE`); in safe mode the bar at the foot says so.
  - **The check mark** starts from the saved selection; YES toggles it. A module that does not fit next to the checked ones (`dkrt_fit`), or that this runtime or device cannot load, stays unchecked and a confirm says why (`<NAME> DOES NOT FIT`, `<NAME> NOT COMPATIBLE`). So does one whose store path is too long to be saved (`<NAME> NOT SELECTABLE`, `PATH TOO LONG`).
  - **The saved selection is the store's list of paths.** APPLY writes that list with your changes (`dkrt-menu-list` `Selection::save`): a saved path the list could not show is kept, and one is dropped only when it was saved when the list was opened and a whole scan found no file for it.
  - **LEFT** opens the SORT and FILTER panel. **RIGHT** opens the row's actions: `LOAD` or `UNLOAD`, `SETTINGS...` (a loaded module with a `menu` function) and `INFO`. INFO is a page of label and value rows; a long value wraps.
  - **NO** closes. With changes pending it asks `APPLY n CHANGES?`; YES saves the selection and runs the change live (unloads, then loads, one job at a time; the rows read `WAITING`, `LOADING`, `UNLOADING`), and a refused job says `<NAME> NOT APPLIED` and offers a restart. In safe mode it asks `APPLY & RESTART?`.
- **SETTINGS...** opens the module's own menu, titled with the module's name without its author, over the view. It is built the first time and kept (one per loaded module, up to 16); each open calls the module's `menu(ctx, menu)` to fill it. The open page holds its module (the lifetime rule is in docs/ARCHITECTURE.md).
- **ABOUT** (`rows_screen.c`): the logo, and the versions, the boot, the modules loaded and the free memory. What is wrong comes first: safe mode, a card the runtime does not write, a stopped DSP, the last fault, a selection that cannot be read, a boot module with no file.
- **HEALTH** and **MEMORY** (the same screen): a label, a bar where the figure is a share of a limit, and the value. HEALTH refreshes about twice a second (`dkrt_poll_add`) and needs `core/health`. MEMORY lists the runtime's pools (`dkrt_capacity`, finding 57).

**Keys.** A view takes the keys its screen uses; the view pool gives every other key its default (an unused TRIG stops; PLAY, STOP, TRK, FUNC and TEMPO pass; a page key or SETTINGS closes the views). While an apply runs the list's keys are held and the rest pass.

**Tests.** `dkrt-menu-list` unit tests; `dkui-host` (`runtime/platform/ui/host/tests/menu.rs`, `browser_view.rs`: the menu's own C over a fake runtime); the `menu-*` stories (`packages/dkstories/README.md`); device tests in `tests/`.

The SETTINGS row keeps the icon of its neighbours (`dk_ui_stock_row`, `runtime/platform/ui/include/dk_ui_core.h`). In safe mode a confirm names the reason when DIGIKIT opens for the first time.

Firmware: DT2 1.17 and DN2 1.12 (the same sites and helpers, found by function hash).

## The interface to the runtime

The module `requires` `core/runtime` and `core/ui`. The runtime's exported C functions (`runtime/core/include/dkrt.h`, written by `patchkit gen` from `runtime/core/abi.toml`) are undefined symbols that patchkit links: `dkrt_scan`, `dkrt_scan_reads` and `dkrt_fit` (the store and what fits), the paged `dkrt_selection_*` calls, `dkrt_restart`, `dkrt_boot_info`, `dkrt_status`, `dkrt_module` (the loaded modules), `dkrt_capacity`, `dkrt_health`, `dkrt_blocks`, `dkrt_poll_add`, `dkrt_poll_remove`, `dkrt_diag`, `dkrt_debug_set` and `dkrt_module_header` (INFO's version). The UI calls are `dk_ui_*` of `core/ui`.

## Notes

- No hook and no firmware include (an app, `layercheck` enforces it): `core/ui` owns the hook at the end of the SETTINGS item list rebuild and asks the runtime for the package's rows (`dkrt_ui_settings_rows`, the `ui.settings_rows` hook), which calls the menu's one entry, `dk_app_settings_rows`, to add the DIGIKIT row. Everything else is `<dk/platform/ui.h>`; the firmware's menu classes (finding 28, 71) are `core/ui`'s concern.
- Memory: the scan table (128 entries), the fit result and the pending state are statics of the module; a view's state is an arena block it gives back when it closes. The card read of INFO is done by the runtime (`dkrt_module_header`). The menu calls `memcpy` and `memset` (the design system's components copy structs); the package defines both.
- Globals a host reads are package statics named by the `MENU_*` ids of `runtime/core/abi.toml` (`packageSymbol` in `packages/test-support/src/rig/runtime-plan.ts`, `pk_hostdir.py`): `TICK` and `LOADED` (a byte a row), `DK_POPUP`, `DK_POPUP_TEXT` and `DK_POPUPS` (the last confirm), `DK_REDRAWS`, `DK_POLLS` and `DK_HEALTH`.
- Findings: [28](../../../docs/findings/28-digikit-menu.md), [34](../../../docs/findings/34-digikit-robustness.md), [38](../../../docs/findings/38-digikit-menu-restart.md), [65](../../../docs/findings/65-fx-routes.md), [71](../../../docs/findings/71-ui-components-1-17.md).
- Emulator tools: `uv run python -m tools.coldfire.digikit_menu_proof run --image dt2-1.17 --regress` (the stock menus on an image with the DIGIKIT hook), `uv run python -m tools.coldfire.digikit_health_proof run`. `mise run dk:dev -- emulator --device dn2 --store 'digikit/pluck,test/dyn-fx-gain-send*'` iterates on the screens in seconds.
