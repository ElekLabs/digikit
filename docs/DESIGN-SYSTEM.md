# Design system

For people who build a screen for the device. It gives the layers, how to choose what to draw with, how to add a component, and the rules that the checks enforce. The reasons and the full component catalogue are in [the design notes](design/design-system.md).

The screen of the device is 128 x 64 pixels, one bit for each pixel. All UI code draws through `const dk_canvas *`.

## A page is two files

- `name_view.c` is the view. It opens the page, takes the keys, moves the focus, reads settings and services, and fills the view struct. It uses the controls and the firmware services.
- `name_screen.c` is the screen. It only draws the view struct, texts included. It uses components. It never uses controls. It keeps no state.

The view calls the screen. The screen calls nothing above the components:

```text
name_view.c    -> controls, firmware services   (keys, focus, data)
     |
     |  fills the view struct and calls name_screen_draw
     v
name_screen.c  -> components -> widgets -> layout -> values -> canvas -> metrics
```

The stories call the same screen with their own view struct. When the view and a story must fill the struct in the same way, a small `name_fill.h` does it. [`modules/tool/digikit/track-manager`](../modules/tool/digikit/track-manager/src/c) is a small example.

## Layers

An error of the check gives the name of a layer. A file of a layer includes only its own layer and the layers in the last column.

| Name | Contents | Where | May include |
| --- | --- | --- | --- |
| `metrics` | Numbers only: the stock measurements. | `sdk/include/dk/ui/metrics` | |
| `canvas` | The draw calls and the glyphs. | `sdk/include/dk/platform/canvas.h`, `dk/design` | `metrics` |
| `values` | Plain types and text functions of the SDK. | for example `sdk/include/dk/core/text.h` | `metrics`, `canvas` |
| `layout` | Splits a box into smaller boxes. | `sdk/include/dk/ui/layout` | `metrics`, `canvas`, `values` |
| `widgets` | One value in a box: an icon, a level, a track cell. | `sdk/include/dk/ui/widgets` | those above |
| `components` | Title bar, lists, rows, track grid and so on. | `sdk/include/dk/ui/components`, `runtime/apps/ui-components/src` | those above |
| `types` | Plain types and text functions of the menu. Each file is named in the map. | `dkm_row.h`, `dkm_wrap.h` | `metrics`, `canvas`, `values` |
| `screen` | A screen and its header. | `*_screen.c`, `*_screen.h` | `metrics` to `components`, `types` |
| `keys` | Key names and input events. | `sdk/include/dk/platform/input_event.h`, `dk/input` | `values` |
| `controls` | Keys and focus: which component gets a key. | `sdk/include/dk/ui/controls`, `sdk/src/ui/focus`, `sdk/src/chooser/view.c` | `metrics` to `components`, `keys`, `system` |
| `system` | Firmware services: views, dialogs, settings, imports. | the other headers of `sdk/include/dk` | not checked |

A view (`*_view.c`) has no layer: the check does not limit what it includes. Components know no keys. The behaviour of a component (cursor, scroll, choice) is Rust code in `packages/dkcontrols`, and it draws nothing.

## How to choose what to draw with

1. Use a component. `<dk/ui/ui.h>` includes all of them. The [catalogue](design/design-system.md#17-component-catalogue-em-2026-12-22-audited-the-same-day) lists them.
2. If the component is correct but a position or a size is not, change its style: copy the stock style (`dk_..._style_stock()`), change a field, and pass it to the draw.
3. Draw on the canvas yourself only when no component fits. If a second screen needs the same drawing, make it a component.

The stock menus and dialogs are different: the firmware draws them. Ask for them through `<dk/platform/ui.h>`.

## How to add a component

1. Write the header `sdk/include/dk/ui/components/<name>.h` (or `widgets/<name>.h`). Put its numbers in `metrics/`. A function with a body of more than one statement goes in `runtime/apps/ui-components/src`, and modules call it as an import.
2. Write the stories in `sdk/stories/components/<name>.c`: one story for each state, and one with the name `<name>-showcase`.
3. Write the contract story in `sdk/stories/components/<name>.contract.c`, and add it to `contracts.c` in the same folder. The device viewer draws this story.
4. Run `mise run stories` to see the pictures. Run `mise run stories:update` to accept them. The pull request shows the images.

The build and `patchkit:repo-check` name each missing file. [dkstories](../packages/dkstories/README.md) has the details.

A screen needs stories too: `sdk/stories/scenarios/<module_name>.c` includes the module's `*_screen.c` and calls its draw, `<file name>_draw`, for each state. A change to a `*_screen.c` runs no device test, because these pictures prove it.

## Rules that the checks enforce

| Rule | Check |
| --- | --- |
| A file includes only what its layer may include (the table above). | `ui-layers` (Clang, part of lint) |
| A `*_screen.c` or `*_screen.h` compiles against what its includes declare. A call that they do not declare fails. | `ui-layers` |
| Screen files are in the folders of [`screen-dirs.txt`](../tools/lint/ui-layers/screen-dirs.txt). | `ui-layers` |
| A screen file has no variable that can change, at file scope or `static`. It declares no function except a screen draw. It has no `#if`: the checks and the stories see the host build only. | ast-grep rule `screen-draws-only` |
| A `*_screen.h` has no function body and no macro that calls. | ast-grep rule `screen-header-declares-only` |
| A story draws each `*_screen.c`. | `mise run stories:check` |
| `packages/dkcontrols` depends on no crate that draws. | `mise run check:layers` |

To run the first checks: `node tools/lint/ui-layers/check.mjs` (it needs `clang`). The files of each layer are in [`tools/lint/ui-layers/map.mjs`](../tools/lint/ui-layers/map.mjs). An exception goes in that file with its reason.

Example errors:

```text
modules/tool/digikit/track-manager/src/c/hint_screen.c:13: ui-layers: the screen layer includes dk/core/module.h (system layer). Instead: a screen file includes only the drawing layers and other *_screen.h files: put everything else it shows, texts included, in its view struct, and let the view fill it.
runtime/apps/digikit-menu/src/probe_screen.c not-drawn: no story calls its draw (sdk/stories/scenarios)
```

## Screens from the stories

These are the pictures the checks compare (Digitakt II, `sdk/stories/golden/dt2`).

| Track Manager | Track name hint | Project |
| --- | --- | --- |
| <img src="../sdk/stories/golden/dt2/track-manager-long.png" width="256" alt="Track Manager"> | <img src="../sdk/stories/golden/dt2/track-manager-hint-named.png" width="256" alt="Track name hint"> | <img src="../sdk/stories/golden/dt2/project-manager-changed.png" width="256" alt="Project screen"> |
