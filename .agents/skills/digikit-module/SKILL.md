---
name: digikit-module
description: >-
  Create, build, check, pack, run, export or import a digikit content module (a machine, or an effect with its own FX page and master or send routes) for the Digitakt II or Digitone II. Use for module:new, module:check, module:pack, module:export, module:import, dk:run, the module.toml manifest, the machine contract (render, note_on, desc), the builder calls in init (dk_machine_add, dk_machine_add_page, dk_machine_page_add_param, dk_fx_add, dk_fx_set_routes), module_ids.h, the [uses] lines and knob and parameter rules. Patched-in core modules: references/patched-in.md. Not for firmware analysis.
---

# digikit modules

The guide is `docs/MODULE-AUTHORING.md`. Read the section you need there; this file only routes you. Run every command from the repository root.

## Module kinds

The packer infers the kind from what the module declares: `[[machine]]` makes a machine, `[[fx]]` an effect, neither a tool (guide section 1; architecture and reasons: `docs/MODULES.md`).

| Kind | What it is | Template |
| --- | --- | --- |
| `machine` | A SHARC+ voice: `render`, `note_on`, `desc` (guide 5.2, 7.1) | `sdk/templates/machine`; a real one: `modules/machine/digikit/pluck` |
| `fx` | A SHARC+ master or send effect with its own page: `process`, `desc` (guide 5.4, 7.2) | `sdk/templates/fx`; a real one: `modules/fx/digikit/freqshift` |
| `tool` | ColdFire C: the constant `dk_module` with `init`, `fini`, `tick`, `menu` and the named imports of `<dk/shared/imports.h>` (guide 5.5, 7.3) | `sdk/templates/tool` |
| `lfo-shape` | 1 to 8 LFO waveforms: one `[[record]] kind = "lfo_shape"` each, 32 literal samples in `SHAPES`; `module:check` validates them with the `lfo` service's rule (guide 5.10) | `sdk/templates/lfo-shape`; the template name only: the pack is a tool (`type = "tool"`), in `modules/tool/AUTHOR/NAME` |

The `core/*` modules are patched into the image. Changes to `core/*` are firmware work and need Em.

A module that needs a resource or API no loaded service provides (a shared table, a firmware hook, a record kind with its own rule) needs a new or changed service: use the `digikit-service` skill. Check `sdk/decl` (`provided = true`) and `services/*` first.

## Workflow

1. Create: `mise run module:new -- KIND AUTHOR/NAME [--dir DIR] [--title T] [--short S] [--no-build]` (guide 3). `KIND` is `machine`, `fx`, `tool` or `lfo-shape`.
   With `--dir`, set `PATCHKIT_MODULES=DIR`.
2. Edit `module.toml` and the source (guide 4 to 7). Reuse `references/dsp-recipes.md`, avoid `references/selas-pitfalls.md`, size with `references/devices.md`.
   A machine and an effect are declared by tables in `src/module.c` (`<dk/platform/declaration.h>`; guide 5.2, 5.4), with their ids in `declared_ids.txt` (`module:pack --write-ids`). The older builder calls in `init` still work: `dk_machine_add`, `dk_machine_add_page`,
   `dk_machine_page_add_param`, `dk_machine_param_set_range`, `dk_machine_param_set_row` for a machine; `dk_fx_add`, `dk_fx_set_routes`, `dk_fx_add_page`, `dk_fx_page_add_param` for an effect. List the ids
   in `module.toml` as `[[machine]]` and `[[fx]]` with `id` and an optional `dsp` (the prefix of the SHARC entry points, when it differs from the id; analog uses `va`).
   `patchkit gen` writes `DK_MACHINE_ID_<ID>` and `DK_FX_ID_<ID>` to `build/gen/module_ids.h`: each is the 0-based position of the entry in its list and the index of its key in the keys table. `mise run module:check` runs `init` in the emulator and writes `[uses.dt2]` and `[uses.dn2]` per device (`"machines.types"`, `"machines.param_rows"`, `"machines.page_rows"`, `"core.arena"` (the pool names of docs/plans/extensibility.md section 11; a key with a dot is written quoted)). Never write them by hand.
   Word numbers go in a shared `src/NAME.h`. The declaration macros (`DK_MACHINE`, `DK_FX`, `DK_PAGE`, ...) are gone from run-time modules. A manifest with `[[voice]]`, `[[param]]` or `[[page]]` is refused.
3. After a change to `module.toml`, `src/module.c`, `devices/*.toml` or `sdk/decl`: `mise run gen:modules` (`-- --check` lists stale files). Never edit `build/gen/`.
4. Build: `mise run module:build -- PATH [--check]` (`patchkit build`; the objects go to `out/cache/dko/<id>/`, `patchkit dko show FILE` shows one). Pack and `dk:run` build what is stale, so this step is optional.
5. Check: `mise run module:check -- AUTHOR/NAME [--device dt2|dn2]` (guide 8; a module with 10 or more device runs is refused until the branch is ready, docs/TESTING.md "A big device run"). The module's own tests live in its `tests/` (`test_<name>_*.py` with a unique basename, `*.test.ts`, `scenarios/*.toml`); no list names them. Code outside the module folder never names the module (`check:layers`, rule `self-contained`; `host = true` exempts a host-protocol module); shared tests use `tests/fixtures/modules`.
   When creating a machine or effect, customize the generated rig cases and expectations for the module before accepting its `test-dsp` results. Run shared `test-dsp-conformance` and complete the techno A/B and second listening source in [DSP quality and listening checks](../../../docs/MODULE-AUTHORING.md#dsp-quality-and-listening-checks).
   Run **DSP → Run rig report** in Workbench or `mise run wb:cli -- module quality AUTHOR/NAME --out DIR --emit json,markdown,html --progress`. Both run the shared baseline and the module's `tests/rig/*.toml`, then render a repeatable WAV A/B. Use `tests/listening.toml` to customize the preview. Repeat `--comparison FILE` to attach previous A/Bs. Keep `quality-media/` beside the reports, and use **Save to workspace** to retain the report in a saved Workbench workspace. [Quality report workflow](../../../docs/INSTRUMENTATION.md#report-a-modules-declarative-dsp-checks)
   A Workbench page (`workbench/index.tsx`, guide 5.8b) reads the device with `const tracks = useQuery(() => mantra.getTracks({}));`: no timer, no refresh button, no "changed" call.
6. Pack: `mise run module:pack -- AUTHOR/NAME --device dt2|dn2 [--trace] [-o FILE.dkm]`. `--trace` is described under Tracing below.
7. Run: `mise run dk:dev -- --module AUTHOR/NAME --no-panel --device dn2 --keys 'tap:...,shot:NAME'` loads the module, opens its page and writes `module.png`, then runs your keys (without `--no-panel` it stays open and serves a browser faceplate). The emulator runs in DSP mode `link` (no DSP code runs, so no sound and no DSP checks; `--dsp sharc --why "TEXT"` only for audio, a word the DSP writes or DSP crash or timing). Listening is Em's: the workbench (`mise run workbench`, with `dk:run --emu`) runs the real DSP; do not start it yourself. On a device with the runtime:
   `mise run dk:run -- AUTHOR/NAME --port Digitakt`. Hardware is Em's decision every time; never flash anything.
8. Log: `mise run dk:log -- --emu follow --module NAME` (guide 11).
9. Share: `mise run module:export -- AUTHOR/NAME` and `mise run module:import -- FILE [--dir DIR] [--replace]` (guide 10).

Each task takes `-- --help`.

## Rules

- **No firmware bytes in the repository.** Modules hold our code and hashes only. Patched images and anything derived from firmware stay under `out/`.
  Never name, copy or quote the vendor DSP toolchain's files.
- **Reserved authors.** `core` and `test` are reserved. Use `digikit` or your own author. `module:new` refuses `core` and `framework`.
- **Commit `build/gen/`** (only `gallery.json` is generated there); do not edit it by hand (guide 4, 6). Do not commit built objects: a content module has no `build/*.dko.json` (they are cache in `out/cache/dko`; only `core/*` commits objects).
- **Drawing.** A tool screen or a machine canvas page draws on a `const dk_canvas *`; every call takes it as its first argument (`canvas->text(canvas, x, y, s)`, `canvas->fill_rect(canvas, x0, y0, x1, y1, 1)`, `canvas->glyph(canvas, g, frame, x, y)`). Draw a part at a place of its own with `dk_sub_canvas box = dk_canvas_sub(canvas, x, y, w, h)` of `<dk/platform/sub_canvas.h>` and pass `&box.canvas`: a box has its own coordinates, cuts to itself and nests. Never copy a canvas the provider handed you; a box value may be copied. Modules built before `self` (runtime below 0.18.1, machines below 0.13.0) are refused at load.
- **Layout.** Lay a screen out with the stateless boxes of `sdk/include/dk/ui/layout/` instead of hand-counted pixels: `dk_layout_rows`/`dk_layout_cols` (equal parts with a gap) and the `_sized` variants (a size above 0 is fixed, 0 shares the rest) write `dk_sub_canvas` boxes into your array (`split.h`); `dk_layout_inset` pads a box (`inset.h`); `dk_layout_place` anchors a w x h child left/centre/right and top/middle/bottom (`align.h`); `dk_layout_grid` lays cells of any size in a `dk_grid` (`grid.h`), and the stock shapes are `dk_knob_grid` (`knob_grid.h`), `dk_layout_list_area` (list beside a scrollbar) and `dk_layout_strips` (title, body, hint). Draw in each part through `&part.canvas` with its own coordinates; the boxes borrow their parent and live on the stack, and a remainder pixel goes to the first parts.
- **Knobs and parameters.** A machine has at most as many `dk_machine_page_add_param` parameters as the device's `param_slots` (Digitakt II 6, Digitone II 8; in order, knob units 0 to 127). A machine has one knob page; it may add canvas pages with `dk_machine_page_set_canvas` (the draw callback is `draw(arg, const dk_canvas *canvas, const dk_page_state *state)`: the canvas is the one `<dk/platform/canvas.h>` surface with `text`, `fill_rect`, `glyph` and `blit`, the state the track, PARAM values and level; `glyph` and `blit` need machines 0.12.0; the input callback is `input(arg, const dk_input_event *event, const dk_page_state *state)`, an encoder turn of a LOCAL control, machines 0.13.0) (shot has a knob page and two canvas pages).
  The knob look is the row template `DK_ROW_ENCODER` (0 to 127) unless `dk_machine_param_set_row(param, R)` sets `DK_ROW_FADER` (0 to 127), `_PAN` (0 to 127, centre 64), `_ONOFF` (0 to 1) or `_TUNE` (4 to 124, centre 64, semitones) or `_PLAY` (0 to 3: REV, REV.L, FWD.L, FWD) or `_SLOT` (a sample slot: looks like the encoder, steps one slot for about 4 counts; machines 0.13.1); the range must fit. Not for effects yet.
  The adapter places word w on a fixed knob (words 0 to 4 on knobs B C E F G on both devices; word 5 is H on the Digitakt II; the Digitone II puts words 5 to 7 on A, D, H). The word is the slot, so a released parameter keeps its word.
  Effect parameters take the next knob of the page, 0 to 7. No data-only machines; `clone_of` is fixed by the profile (guide 5.2, 5.3, 5.7).
- **Components.** A canvas page draws with the SDK widgets in `<dk/ui/widgets/*.h>` and components in `<dk/ui/components/*.h>` (`<dk/ui/ui.h>` includes all tiers). Layout makes boxes and components fill the box they are given (no x or y): `dk_layout_strips`, `dk_layout_list_area`, `dk_layout_list_rows`, `dk_layout_grid`, `dk_layout_rows`/`cols`, `dk_layout_inset`, then `dk_title_bar_draw(&title.canvas, text, NULL)`, `dk_selection_row_draw(&row.canvas, icon, text, selected, NULL)`, `dk_scrollbar_draw`, `dk_hint_strip_draw`, `dk_page_dots_draw`, `dk_value_bar_draw`, `dk_param_row_draw`. Widgets take a box and a `dk_place`: `dk_value_glyph_draw`, `dk_encoder_draw`, `dk_level_draw`, `dk_tune_draw`, `dk_slot_draw`, `dk_zoom_draw`, `dk_choice_icon_draw`, `dk_indicator_draw` (pass a glyph of the module's set, `#include <dk_glyphs.h>`, e.g. `&dk_glyph_widget_knob`). The trailing `style` is NULL for the stock look; `dk_<component>_style_stock()` gives a value to change. Clear your own background first. `mise run stories` previews each one (showcase and edge cases); see `docs/design/design-system.md` (Composition).
- **Actions and default keys** are const tables, not calls and not `module.toml` lines: export `dk_module_actions` (`<dk/platform/actions.h>`) and `dk_module_bindings` (`<dk/platform/bindings.h>`) with their `_count`, and `patchkit pack` reads them from the built module. A binding names an action of the same module (`.target`), a source (`.source = DK_SOURCE_KEY` with a hold key (`DK_KEY_*`, 0 for none) and a press key or key group in `.code.key`, or `DK_SOURCE_CC`, `DK_SOURCE_NRPN`, `DK_SOURCE_NOTE` with `.code.midi.number`; only a key makes the module need the shortcuts service)  (`DK_KEYGROUP_TRACK`: the callback gets the pressed key's place as `index`). Example (track-solo):

      const dk_action_def dk_module_actions[] = {
          {.size = sizeof(dk_action_def), .id = "solo", .label = "Solo track", .kind = DK_ACTION_TRIGGER, .on = on_solo},
      };
      const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];
      const dk_binding_def dk_module_bindings[] = {
          {.size = sizeof(dk_binding_def), .target = "solo", .source = DK_SOURCE_KEY,
           .code.key = {.hold = DK_KEY_NO, .press = DK_KEYGROUP_TRACK}},
      };
      const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

  A shortcut for one page of the module names it in `.scope`; declare the page id once (`static const char page_id[] = "my-page";`) and use it as the view desc's `.id` and as the action's `.scope`: patchkit cannot see which ids a module opens, so a second spelling that does not match never fires. The page is the one that was on top when the chord's first key went down.

  The module has a soft need on the shortcuts service (it loads without it); the removed `[[shortcut]]`, `dk_shortcuts_open` and `dk_shortcuts_bind` are not read or linked.
- **No fixed type number** for a run-time machine. The runtime assigns it at load. Never write a number into code or a test.
- **Effects.** MIX, the route and the send amounts belong to the framework. Write the wet signal only and do not assume you are last (guide 5.4, 7.2).
  Never rename the module id or the effect `id` after release.
- **Elektron files stay stock.** Digikit data lives in the runtime's settings store, not in kit, project or pattern files.
- **Versions.** Per surface (docs/plans/sdk-versioning-by-service.md): the runtime release in `sdk/decl` for the runtime-served imports, and each service's own version for its imports (`machines`, `fx`, `samples`, `project`, `shortcuts`); each import has `since` on its surface's scale. A module that links a runtime import and needs another runtime major or minor, or a higher patch, is refused (`E_CONTRACT`): repack with the device's runtime MINOR (guide 9). A module that links only service imports needs no runtime version; a service need is refused (`E_IMPORT`) unless the provider has the same MINOR and a patch at least the need's (0.x).
- **Tests.** Use the owner's checks (`mise run test:changed`). Do not run the emulator when a static answer is enough, and bound every run.
- Facts go in `docs/findings/` with the marks [V], [D], [O], not in handovers.

## Tracing

Opt-in marks that compile to nothing without `--trace` (same objects, byte-identical `.dkm`). Full text: `sdk/README.md`, "Tracing".

- C: `#include <dk/core/trace.h>`, then `DK_TRACE_LOG("msg", value);` (calls `dk_log` at the trace level).
- SHARC+: `#include "dk_trace.inc"`, then `DK_STEP(3, R0);` stores 3 in `_dk_step` using the scratch register you name (free at that point).
- Build: `module:pack -- ID --device dt2 --trace`, `module:check -- ID --trace` (size lines), `dk:dev -- ID --store ID --trace`. `--trace` defines
  `DK_TRACE` for C and SHARC+ sources and sets the trace bit in the `.dkm` header (`patchkit dkm-info` shows it).
- You see it as ` TRACE` on the module's row in DIGIKIT, ABOUT, and as `STEP n` in the fault record (the core clears `_dk_step` before each call
  into a module). A traced module imports `_dk_step` from `core/dyndsp`: a runtime without it answers `DSP IMPORT`.
- Do not ship a traced `.dkm`. The fixture is `tests/fixtures/modules/dyn-fx-gain`; the zero-cost proof is `packages/patchkit/tests/trace.rs`.

## Firmware functions for a core adapter

Only `core/*` adapters need firmware addresses. Use the firmware-query skill: `fw.py atlas TERM`, then `fw.py catalog TERM -i IMAGE --grade`. Check the
candidate on both devices and confirm callers with `tools/coldfire/refscan.py`. Content modules never use anchors.

## References

- `references/dsp-recipes.md`: tested assembly from pluck and the deleted master-drive (parameter to float, block loop, noise, one-pole, all-pass, delay line, comb, silence, ramp).
- `references/selas-pitfalls.md`: assembler forms that are wrong on the silicon and what to write instead.
- `references/devices.md`: Digitakt II against Digitone II (budget, voices, parameters, memory, loader limits, effects).
- `references/patched-in.md`: patched-in modules (anchors, claims, `patch`, `module:dev`, `patch:test`). Only `core/*` adapters are patched in.
- `docs/findings/54-module-cookbook.md`: what each reference module taught. Add to it with every module.
- `docs/MODULES.md` (architecture and reasons), `modules/README.md`, `docs/PATCHING.md`.
