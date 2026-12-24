# Design system

For people who build a screen for the device. It gives the layers, how to choose what to draw with, how to add a component, and the rules that the checks enforce. The reasons and the full component catalogue are in [the design notes](design/design-system.md).

The screen of the device is 128 x 64 pixels, one bit for each pixel. All UI code draws through `const dk_canvas *`.

## Layers

Each layer uses only the layers below it.

| Layer | Contents | Folder |
| --- | --- | --- |
| Screens | One whole page. It draws a view struct. | `*_screen.c` |
| Controls | Keys and focus: which component gets a key. | `sdk/include/dk/ui/controls`, `runtime/apps/ui-components/focus` |
| Components | Title bar, lists, rows, track grid and so on. | `sdk/include/dk/ui/components`, `runtime/apps/ui-components/src` |
| Widgets | One value in a box: an icon, a level, a track cell. | `sdk/include/dk/ui/widgets` |
| Layout | Splits a box into smaller boxes. | `sdk/include/dk/ui/layout` |
| Metrics | Numbers only: the stock measurements. | `sdk/include/dk/ui/metrics` |

Below all layers is the canvas. The drawing layers (components and below) know no keys. The behaviour of a component (cursor, scroll, choice) is Rust code in `packages/dkcontrols`, and it draws nothing.

A page is two files:

- `name_screen.c` draws. The caller gives it all data in a view struct. It keeps no state.
- `name_view.c` opens the view, takes the keys, reads settings and services, and fills the view struct.

[`modules/tool/digikit/track-manager`](../modules/tool/digikit/track-manager/src/c) is a small example.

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

A screen needs stories too: `sdk/stories/scenarios/<module_name>.c` includes the module's `*_screen.c` and draws each state. A change to a `*_screen.c` runs no device test, because these pictures prove it.

## Rules that the checks enforce

| Rule | Check |
| --- | --- |
| A layer includes only the layers below it. A screen includes no key, settings, files, focus or view header. | `ui-layers` (Clang, part of lint) |
| A `*_screen.c` has no state, no view, focus, settings, files or service call, and no `DK_KEY_` name. | ast-grep rule `screen-draws-only` |
| A story draws each `*_screen.c`. | `mise run stories:check` |
| `packages/dkcontrols` depends on no crate that draws. | `mise run check:layers` |

To run the first check: `node tools/lint/ui-layers/check.mjs` (it needs `clang`). The layers and their folders are the table in [`tools/lint/ui-layers/map.mjs`](../tools/lint/ui-layers/map.mjs). An exception goes in that file with its reason.

Example error:

```text
sdk/include/dk/ui/widgets/trig_hint.h:7: ui-layers: the widgets layer includes dk/ui/components/title_bar.h (components layer). Instead: move the shared part down into widgets, layout or metrics.
```

## Screens from the stories

These are the pictures the checks compare (Digitakt II, `sdk/stories/golden/dt2`).

| Track manager | Track name hint | Project |
| --- | --- | --- |
| <img src="../sdk/stories/golden/dt2/track-manager-long.png" width="256" alt="Track manager"> | <img src="../sdk/stories/golden/dt2/track-manager-hint-named.png" width="256" alt="Track name hint"> | <img src="../sdk/stories/golden/dt2/project-manager-changed.png" width="256" alt="Project screen"> |
