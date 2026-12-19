# core/ui-components

The drawing of the UI components that modules call as imports, linked into the **system package** (`digikit/system.dksp`) next to the DIGIKIT menu (`[package_part]` of `module.toml`; `patchkit syspkg build --part`). Design: [docs/design/design-system.md](../../../docs/design/design-system.md), "Where component code lives".

Today: the parameter page, row and cell (`src/param_page.c`, `src/param_row.c`: `dk_param_page_draw`, `dk_param_row_draw`, `dk_param_cell_draw`, `dk_param_cell_draw_picture`, `dk_param_text`). The SDK headers (`sdk/include/dk/ui/components/param_page.h`, `param_row.h`) keep the style structs, the cell, the metrics and the constructors, and declare the functions; the package's import table (`runtime/core/src/rs/src/package/imports.rs`, `ui_components.rs`) hands them to the modules that name them; each import has a `since` in `sdk/decl/imports/runtime.toml`, which `patchkit pack` writes into the module as its runtime floor.

- **One drawing.** The host stories (`packages/dkstories/build.rs`) and the host C tests (`sdk/tests/host-c.test.ts`, the mantra page test) compile these same files, so the goldens are what the device draws. No allocation, no state.
- **A style that crosses the boundary** starts with `size` and `version` (made by `dk_param_row_style_stock()` or `dk_param_page_style_stock()`) and is checked on every call; a mismatch is logged (`dk_ui_style_refused`, `package/ui_components.rs`) and draws nothing; a hosted build aborts.
- **Safe mode never depends on it.** Flashed code includes no component header: rule `flashed-components` of `mise run check:layers`.
