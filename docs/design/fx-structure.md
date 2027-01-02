# The structure of the fx service

Status: **agreed with Em, 2026-12-21; being built.** PR 3a of the [extensible architecture plan](../plans/extensible-architecture.md). Read in the code at the head of PR #1353 (`fix/visible-failures`); nothing was run. What the knobs and pages should become is in [FX host model](fx-host-model.md); this document is only about the shape of the service.

## 1. What is wrong today

**One effect lives in three tables.** Each has its own idea of who owns row `k`:

| Static | File | Holds | Owner of the row |
| --- | --- | --- | --- |
| `DKRT_FROWS` | `rows.rs` | what the DSP runs: code, state, MIX, route, amounts | `fx_owner[k]` |
| `DKRT_FXP` | `fxpage/state.rs` | the page: texts, knob values, defaults, what was parked | `owner[k]` |
| `DKRT_FXS` | `fxsend/state.rs` | the send: route, cell, module ID, amounts | `route[k]`, `row[c]`, `id[k]` |

The owner object `Fx` holds none of them. About 35 free functions change them, and any file may.

What follows from that:

- **8 of 12 modules import each other in a loop.** `fxpage` and `fxsend` call each other in both directions.
- **Loading an effect is one function of over 110 lines** (`fxpage::apply`) that copies texts, leases knob rows, asks for a send, seeds the kit, writes the page, rebuilds the list and registers glyphs. It undoes its steps by hand.
- **The same step is done in several places.** The link state of an effect is forgotten in three. "Which rows are in use" is counted in three.
- **A route has three types:** an enum, `u8` constants and `u32` constants.
- **`routing.rs` holds three things:** the menu's text, the two popups, and waiting for a reload.

## 2. The owners

`Fx` is the root. It owns the parts, and it is the only one that knows the order of a load or an unload. A part never imports `Fx` or another part.

```text
                     Fx  (runs load, unload, tick)
   ┌────────┬────────┬───┴────┬────────┬──────────┐
Effects   DspRows   Knobs   Sends    Pages    RouteChange
   └────────┴────────┴───┬────┴────────┴──────────┘
             effect (types)  ·  image (device facts and addresses)
```

| Owner | Owns | Verbs |
| --- | --- | --- |
| `Effects` | which module and effect each row holds, its route and allowed routes. The one answer to "who owns row k" | `claim`, `place`, `remove`, `of_module`, `iter` |
| `DspRows` | what the DSP is told for each row | `claim`, `set_route`, `set_mix`, `next_step`, `clear`, `release` |
| `Knobs` | the knob rows, their texts and glyphs, the values and defaults, values parked for a reload | `lease`, `seed`, `tick`, `park`, `release` |
| `Sends` | the send cells and the amount of each track | `lease`, `tick`, `release` |
| `Pages` | the page rows and the FX list the firmware reads | `publish`, `retract` |
| `RouteChange` | a route the user picked and the reload it waits for | `request`, `poll`, `effect_gone` |

`RouteMenu` draws the two popups and calls `RouteChange`. It keeps no state of its own.

A row of `Effects` is one of three things, so that "claimed by the DSP part but not loaded yet" has a name instead of two tables that disagree for a moment:

```rust
enum Row { Free, Claimed { module: ModuleOwner }, Loaded(Effect) }

struct Effect { module: ModuleOwner, id: EffectId, routes: Routes, route: Route }
```

## 3. Loading an effect: before and after

Before, `fxpage::apply` does all of it and calls `fxsend::apply` in the middle. After, `Fx` runs three stages: decide, take, publish. Only the first two can fail.

```rust
fn load_effect<C: CoreApi>(&mut self, core: &C, module: ModuleOwner, record: &EffectRecord) -> Result<(), Status> {
    // decide: reads only
    let row = self.effects.claimed_row(module, record.index())?;
    let route = placement::route(&self.chain, &self.effects, record, saved_route(core, module))?;

    // take: a refusal gives back what was taken, newest first
    let knobs = self.knobs.lease(core, row, record)?;
    if let Err(refused) = self.sends.lease(core, row, route) {
        self.knobs.release(core, knobs);
        return Err(refused);
    }

    // publish: cannot fail
    self.knobs.seed(core, row);
    self.dsp.set_route(row, route, self.sends.amounts(row));
    self.effects.place(row, Effect::new(module, record, route));
    self.pages.publish(core, &self.effects, row, record);
    Ok(())
}
```

Unload is the same list backwards, in one place.

**Safe to repeat** (Em, 2026-12-21). Loading an effect that is loaded, or removing a module twice, leaves the same state as once. A refused load can be tried again. Tests do each twice.

**The route is decided by `packages/device-model` (`chain`).** `Planner::place` also picks a DSP row, which the loader has already done, so the part that picks the route becomes `Planner::route` and `place` calls it. `placement.rs` turns the effect, the saved route and the rows in use into the planner's `Wish` and `Used`. The generated tables in `ports/bindings/chain` are compiled into `fx`, and the one for the running device is chosen once, at start, as the other device facts are. `swap` learns to check for room.

## 4. Files

```text
before                              after
src/fx.rs             115           src/fx.rs               the owner: parts, start, verbs
src/records.rs        128           src/fx/load.rs          load and unload
src/dsp/part.rs        56           src/fx/provider.rs      the parts of the service contract
src/builder.rs        695           src/declared/           as today, split: collection, lowering, commit (deleted in PR 3d)
src/wants.rs, rule.rs 114           src/declared/           row_wants.rs, effect_rule.rs
src/rows.rs            49           src/effects.rs          Effects, Row, Effect
src/dsp/mod.rs        578           src/dsp_rows/           dsp_rows, publish, check
                                    src/dsp_guard.rs        FxGuard
src/fxpage/ (13 files)              src/knobs/              knobs, knob_row, kit_values, parked
                                    src/pages/              pages, effect_list
src/fxsend/ (9 files)               src/sends/              sends, amounts, send_cell
src/fxsend/effect.rs, route.rs      src/route.rs            the one Route, from dkdevice-model
                                    src/placement.rs        the question to the planner
                                    src/route_view.rs       what another task may read
src/routing.rs        504           src/route_change.rs     the pick, the save, the reload
                                    src/route_menu/         route_menu, menu_text
src/fxpage/table.rs, facts.rs,      src/image/              facts, tables (generated), words
  tables.rs, layout.rs, symbols.rs                          and the statics assembly reads
src/slots.rs            2           deleted
```

`dks/src` keeps its files, except that `builder.rs` becomes `exports.rs` and the popup glue moves out of `routing.rs` into `dks/src/ui.rs`.

## 5. What stays where it is

- **Statics that assembly or another task reads:** the page table, the list, the IDs and defaults of the kit hooks, `VIEW`. They sit in `image/` or beside their owner, and only that owner writes them.
- **Two words that device tests read by name** (`DKRT_FXP` + 16, `DKRT_FXS` + 16, and the fields `fx-pages-ui.ts` reads). The tests move to a small named counter block, `DKRT_FX_COUNTS`, in the same PR.
- **The builder.** PR 3d deletes it when modules declare tables, so it is split and not improved.
- **How a knob turns, draws and is saved.** The kit bytes, the settings keys and the DSP words do not change.

## 6. What changes for a user

Nothing, with one exception (section 9): an effect that only works on a send, on an image with no send page. Today it runs on the master there. By the rule agreed on 2026-12-21 it does not load. No image built today is like that: the Digitakt II and Digitone II both have sends, and the Syntakt has no effects.

By the same rule, an image that has the send page but no send slot counts as full: an effect that wants the send is refused there and never moved to the master. An image without a send page offers no send, so an effect that also allows the master runs there, as before. No device of today has zero slots.

## 7. Tests

**First, before anything moves,** host tests for what has none today:

- a route picked in the menu, through the save, the reload, the toast, and an effect that goes away while it waits;
- send amounts changed on a track, and restored after a reload;
- a reload that keeps the user's knob values, and one after a kit change that does not;
- a load that fails at each step in turn leaves everything as it was.

**After,** each owner has its own unit tests over `FakeCore`. The tests that read the statics (`fxsend::used()`, `DKRT_FXP_*` fields, `set_page_owner_for_test`) ask the owner instead. `placement` is a table of cases: saved, default, not allowed, full, no send on the device.

**Device run:** the existing DN2 and DT2 effect tests, once, together with `lfo` and `project`.

## 8. Order of the commits

Each one passes the host tests on its own.

1. The missing tests.
2. Break the loop with moves only: the contract parts to `fx/`, constants and the word map to `image/`, the popup glue to `dks`. Proved with `moved-lines` and `objdiff`.
3. Rename and split the files.
4. `Effects`, and one owner per table: the free functions become methods, the statics become fields.
5. `load.rs`: one load and one unload.
6. The planner decides the route. One `Route` type.
7. The track count from the device profile. Dead code goes: `slots.rs`, `relist`, `tab_of`, `bound_slots`, `Fx::routing`.

**Measures:** import loop 8 of 12 to none; free functions that change state from about 35 to none; `write_knob_row` takes a type in place of 9 arguments (`dks_knob` keeps its 8, because the firmware calls it, and the builder goes in PR 3d); at most +6 KB of code (Em, 2026-12-21; the first owners took 2 KB, spread over many small functions), no more memory.

**Stop and ask if** the packed size goes over, a kit or setting byte would change, or a step needs a change in the runtime.

## 9. Agreed (Em, 2026-12-21)

1. The owners in section 2 and their names.
2. An effect that only works on a send does not load on an image with no send page. It is the same rule everywhere.
