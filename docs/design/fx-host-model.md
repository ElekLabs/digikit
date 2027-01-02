# FX host model: the fx service on the machines service's model

Status: agreed (2026-12-16): Em took every recommendation in section 10. Nothing is built. Marks: **[read]** read in the tree at origin/main (6c3d092c2), **[inferred]** concluded from what was read, **[open]** undecided or unmeasured.

Sources read: AGENTS.md, docs/ARCHITECTURE.md, docs/ENGINEERING.md, docs/design/device-data.md, the service shape document ("service shape" below; deleted on 2026-12-21, its rules are in docs/ARCHITECTURE.md "Service code pattern" and the extensible architecture plan; section and rule numbers below refer to the deleted text, readable with `git show 2d11cd8c2f:docs/design/service-shape.md`), `services/fx`, `services/machines`, `packages/dkcontrols`, `sdk/decl/fx.toml`, `sdk/include/dk/fx/gen/imports.h`, `modules/fx/digikit/ascend`, `devices/*.toml`, `docs/plans/signal-chain-model.md`, and `docs/plans/module-value-labels.md` (value-labels, on the design-system lane, not on main). Every `file:line` was re-read on this branch.

**File names.** This document was written before the fx service was restructured. Its paths name the old files: `fxpage/` is now `pages/`, `knobs/` and `image/` (`layout.rs`, `facts.rs`), `fxsend/` is `sends/` (`send_cell.rs` is the old `apply.rs`), `fx/load.rs` holds the load path of the old `apply.rs`, and `dsp/mod.rs` is `dsp_rows/`. Line numbers are those of the old files.

Facet step 3 (service shape section 2.9) waits on this document. The machines service is the model: its module rows are stock rows used only for storage (`services/machines/src/controls/knob_turns.rs:1-2` [read]), and the service owns the turn (`knob_turns.rs`, `machines.rs:221`, `dks/src/fw.rs:177-240`, rule in `dkcontrols`) and the page draw (`native_page/paint.rs:67`). This document asks what the fx service needs to be the same.

## 1. Problem

1. **Every FX knob is a copy of a stock Delay row, so the service has two value kinds.** `apply` picks `TPL_BIPOLAR` (Delay "Stereo Width", -64..+63) when the knob record says bipolar, else `TPL_PERCENT` (Delay "Feedback HPF", 0..127), and the MIX word takes `TPL_MIX` (Delay "Mix Volume") (`services/fx/src/fxpage/apply.rs:54-58, 64-72` [read]). The templates are device facts (`fxpage/facts.rs:17-20`, `fxpage/tables.rs:14-16`, `devices/digitakt-ii.toml:256-258`, `digitone-ii.toml:244-246` [read]). The SDK has the same two kinds (`DK_PERCENT`, `DK_BIPOLAR`, `sdk/include/dk/fx/gen/imports.h:46-61` [read]). The send knob copies `TPL_PERCENT` too (`fxsend/apply.rs:84,103` [read]). The firmware's own page code then shows and edits the value (`fxpage/mod.rs:8-9` [read]), so the display is the template's. The value is a raw s16 in 0..0x7f00 that the tick maps linearly to `[min, max]` (`fxpage/mod.rs:12-14`, `fxpage/record.rs:86`, `fxpage/tick.rs:147-158` [read]). A knob declared 0.04..0.30 (Ascend's RATE, `modules/fx/digikit/ascend/src/module.c:11` [read]) therefore shows a percent-class number; its unit is not shown [inferred from the template; confirm once on a device]. A time, a dB level or a choice cannot be declared. The machines service lifted this (rows are stock only for storage); fx did not.
2. **No roles.** MIX is word 8 (`WORDS = 8`, the knobs and MIX, `fxpage/layout.rs:8`; the last word, `apply.rs:64`) and the SDK says "MIX is not a param: the adapter owns it" (`sdk/decl/fx.toml:8`; `dk_fx_set_mix` only sets its default, `fx.h:75-83` [read]). The send amount is another page, another row block, another template (`rows.block` owner 3, `fxsend/apply.rs:84-110`). Nothing says "this is the mix" to a device or a tool; the position and the class are in code.
3. **Silent device gaps.** `devices/syntakt-chain.toml` has `[chain.slots]` `total = 0` and `send = 0` and no `[fx]` section (only `digitakt-ii.toml:242` and `digitone-ii.toml:237` have one [read]). `device_facts` returns `None` for it (`fxpage/facts.rs:48-50`), and the service refuses with `E_NO_REGISTRY` (`fxpage/table.rs:242-245`), the same code as "image without blocks". The service's targets are two devices (`services/fx/dks/module.toml:16-18`), and a module's effect count is checked against `fx_slots` only at pack (`packages/patchkit-module/src/register.rs:698-702`). Send cells differ per device (`send_slots` 2 on dt2 `devices/digitakt-ii.toml:209`, 1 on dn2 `digitone-ii.toml:203`): a send effect with no free cell, or no send page at all, "stays on the master" with no message (`fxsend/mod.rs:6-7`, `fxsend/apply.rs:76-80,127`; `:53` for an image with no cells [read]). A module that asks for SEND only gets the master, and nothing tells its author.
4. **More than 7 knobs fails late and with two codes.** `FX_KNOBS = 7` (`builder.rs:26`). The collection is sized for `effects * 7` knobs in total (`builder.rs:121`): an eighth `dk_fx_page_add_param` on a one-effect module sets `E_DECL_FULL` (`builder.rs:269`, "kept for the commit", `:95`), on a module with two effects it passes the call and fails the commit with `E_FORMAT` (`builder.rs:493-500`) [read]. `module:check` runs the commit per device (`tools/patchkit/pk_committed.py:50-66`), so the author sees "commit failed" with a code, not "page ASC has an eighth knob (name)". The same fault, two codes, no call named [inferred].
5. **The route lives in settings, the send amounts in the project.** The route is the setting `fx/route/<module id>`; each kit has its own send amounts, kept in the project's `.dkp` (`fx/send/<module id>` is only the start value; [digikit-project](digikit-project.md) section 9); the send row has the Delay value class "no p-lock" and no CC (`fxsend/mod.rs:3-9`; the reason: the sound loader zeroes the Sound index and the saver does not write it, `devices/digitakt-ii.toml:266-269` [read]). So a send amount is not a kit or pattern value and cannot be p-locked or an LFO target. The FX knobs are also "no p-lock" by template (`digitakt-ii.toml:269`). Whether the stock FX array has any p-lock or LFO path at all is **[open]**: nothing in this tree says that the stock Delay or Reverb knobs are p-lockable, and "not lockable" may be stock behaviour, not ours.

## 2. The model

The fx service in the shape of service shape sections 1 and 2.3 (device facets are a part inside an L3 service, not a layer; the lines below are the call chain):

```text
  module (C SDK)            dk_fx_add, dk_fx_page_add_param(kind, role), dk_fx_set_routes
      |                     same calls on every device that has FX
      v
  fx service logic          one path: build the page, own value kinds and roles,
      |                     turn, draw, route, persist; generic over the facets
      v
  fx facets (Rust traits)   FxSlotsFacet, FxParamStoreFacet, FxRoutesFacet, FxLinkFacet
      |                     no default methods, static dispatch, combined in FxFacets
      v
  per-device impls          Sharc (dt2, dn2: kit array, rows_info blocks, link window 2),
      |                     Peer (st: later), None (declared unsupported)
      v
  ports + device data       ports/ anchors, devices/*.toml [capabilities] fx, [fx], [limits]
```

What moves up into service logic (today it is `fxpage/` and `fxsend/` code that reads facts out of a 64-word table):

- **Value kinds, turn and draw.** A parameter's kind (section 5) decides its curve, its step, its text and its range; the service steps it with `dkcontrols` (`TurnCurve`, `KnobMotion`) exactly as `services/machines/src/controls/knob_turns.rs` does. The stock row only stores the s16 and keeps the kit save, load and (where a device has them) LFO and MIDI CC routes. The raw format stays 0..0x7f00 so saved kits and the DSP words keep their meaning [inferred: `record.rs:86`, `tick.rs:147-158`].
- **Roles** (section 4): the module declares what a parameter is for; the device data says where that role sits.
- **Route decisions.** `saved_route`, `routes_of` and the placement already have a model: `packages/device-model` (`chain`) (`Route`, `Slots`, `Planner`, plan P3 in `docs/plans/signal-chain-model.md:160-166`). `FxRoutesFacet` is the device side of that plan; this model adds nothing to its nouns and does not replace it.

What stays in the facets: how a value is stored and read (a halfword of the kit array at an index, a Sound-array cell), how a page row is published to the firmware, how a word reaches the effect (SHARC link window 2, a peer lane).

## 3. Facets

Names follow service shape E2 (2.10: the `Facet` suffix; required methods only). Typed errors, never a neutral value (R3, 2.5).

| Facet | Concern | Methods (all required) |
| --- | --- | --- |
| `FxSlotsFacet` | the effect rows and pages the device has | `rows() -> u32` (0 is "none", only valid with `fx = "none"`), `claim(owner, effect) -> Result<Row, FxError>`, `release(row)`, `publish_page(row, &PageView) -> Result`, `retract_page(row)`, `page_list_rebuild()` |
| `FxParamStoreFacet` | where a knob value lives | `lease_value_row(row, word, store: ValueStore) -> Result<Code>`, `release_value_row(code)`, `read(row, word) -> i16`, `write(row, word, raw: i16)`, `defaults(row, &[i16])`, `persist_save(&mut Record)`, `persist_load(&Record)` |
| `FxRoutesFacet` | master, send and (later) track routes and the send amounts | `routes() -> RouteMask`, `cells() -> u32`, `attach(row, Route) -> Result<(), RouteRefusal>`, `detach(row)`, `send_amount(track) -> u8`, `set_send_amount(track, u8)` |
| `FxLinkFacet` | how a word reaches the effect | `push(row, Word, f32) -> Result`, `set_mix(row, f32)`, `flags(row) -> RouteFlags` |
| `FxFacets` | the per-device bound (service shape 2.10, decision 2) | combines the four; `FxService<D: FxFacets>` |

How the current code maps (all [read]): `FxSlotsFacet` is `fxpage/apply.rs:14-189`, `fxpage/list.rs` and `device_facts` (`facts.rs:48`); `FxParamStoreFacet` is the `tick.rs` reads and `kit.rs`, `fxpage/kit.rs:41` `in_ddr`, and the `fxp_load` and `fxp_save` hooks; `FxRoutesFacet` is `fxsend/` (`apply.rs`, `route.rs`, `tick.rs`); `FxLinkFacet` is `dsp/mod.rs` plus `tick.rs:147-158`. The template codes (`template_percent`, `template_bipolar`, `template_mix`, `send_template`) become a private detail of the Sharc impl of `lease_value_row`: the service says "a row for a Percent value" and the impl picks the stock row that stores it.

`ValueStore` names where a value is kept (`Kit`, the effect array; `Sound(track)`, the send cell; `Setting(key)` later if a route amount moves, section 8). Nothing in the service branches on it.

## 4. Roles

A role says what a parameter is for, so devices and tools place and treat it without a position convention.

- **Declared by the module**: `dk_fx_page_add_param(page, name, short, kind, min, max, def)` gains a trailing role argument in a new `dk_fx_page_add_param_v2`-style surface (SDK fx MINOR; clean break accepted, modules are few). Default `DK_FX_ROLE_NONE`. `dk_fx_set_mix` becomes `role = DK_FX_ROLE_MIX` on an explicit parameter, so MIX is a declared knob with a kind and a label like any other (today it is a hard-wired word with a fixed name "Mix" and short "MIX", `fxpage/apply.rs:64-67`). A module that declares none gets the implicit MIX as today (no change for Ascend and Freqshift).
- **Roles**: `mix` (the dry/wet blend; the adapter applies it), `send` (the amount on a send route), `level` (an output trim), `time` (a time value: ms or a note length, with the tempo, later). Only `mix` and `send` exist today as code; `level` and `time` are named here so the kinds in section 5 have a place to attach and are added when a module needs them **[open, decision 3]**.
- **Mapped per device in device data**, in `[fx.roles]`: for `mix`, the page position (the level slot, code 8 on dt2 and dn2: `fxpage/apply.rs:67`), the value kind; for `send`, the page (`page_first + fx_slots`, the track FX key list, `fxpage/table.rs:229-234`) and the cell indices (`send_indices`, `digitakt-ii.toml:293`, `digitone-ii.toml:280`). The generator already writes `tables.rs` from `[fx]` (`patchkit gen`, kind `rust-fx-tables`); it writes the role table too. A role a device cannot place is a build failure for that (module, device), not a drop (section 6).

## 5. Draw and turn: who owns them

**Value kinds** (the service's closed set, in `dkcontrols` data): `Percent`, `Bipolar`, `Level` (dB), `Time`, `Choice` (labels). Each is a `TurnCurve` plus a formatter; the device-data curves of the design system plug in at `KnobTurns::set`'s successor, the same single place the machines service names (`knob_turns.rs:19`). Raw storage is unchanged, so the five kinds cost no kit migration.

**Turn.** The service steps its own rows. For machines this is `row_turn` called from the machine page's turn hook (`dks/src/fw.rs:180-240`). The FX view's encoder path is **not** one of the eight hooks of the fx file (`services/fx/dks/module.toml:70-102`: page descriptor, tab label, filter test, list and array load, init, key list, sound-load exit) [read], so a turn hook for the FX view needs a firmware anchor that is not in `ports/` yet **[open]**. Work item: find the stock encoder entry for the FX pages (`firmware-query`, read-only, half a day). If it is the same entry as the machine page's, one shared `ParamTurn` owner serves both services (decision 7); if not, a second hook in the fx file. The knob state (`KnobMotion`) is per row as in machines.

**Draw.** Today the firmware draws the row from its template (`fxpage/mod.rs:8-9`). Two ways to own the text: (a) the row formatter the value-labels plan puts on the stock text path (`pf_label_fmt`, one shared call for the Sound, Fx, Midi and Trig sets; the plan's phase 4 is "fx service call and records ... 1.5 days after the machine path is proven", `docs/plans/module-value-labels.md:97`), which covers the cell, the header and the p-lock header with no page of our own; (b) a native page like machines' (`native_page/`), which draws everything but replaces the firmware FX page. Recommendation: (a), because it is already planned and keeps the stock page, its glyph cells (`dk_fx_param_set_glyph`, `fx.h:36-44`) and its row layout. `Choice` is the value-labels `dk_fx_param_set_choices` call, so labels are one kind of the set, not a second mechanism.

**Design-system components.** Where a value needs more than text (a level meter, a time as notes), the page draws a design-system component into the cell box through the `dk_canvas`; the fx kinds map to the components by a table in the SDK, so a module names a kind and never a component. Nothing here depends on the design system landing first: kinds draw as text until it does.

## 6. Device gaps become declared capabilities and build failures

Following service shape R3 (2.5), per (module, device):

- `[capabilities] fx = "sharc-chain" | "peer-lane" | "none"` in `devices/*.toml` (dt2, dn2: `sharc-chain`; st: `none`). `devdata.rs` `validate` cross-checks it (the way `dsp = "peer"` needs `[container] cf2`): `fx != "none"` needs an `[fx]` section with `fx_slots > 0`, and `none` needs `fx_slots = 0`, no `[fx]`, and no `[[rows.block]]` with `limit = "fx_slots"` (st has one at `devices/syntakt.toml:255-258`, which today reserves zero rows).
- `FxSlotsFacet` has an impl for every device that builds the fx service. For `none` the service is not built for the device; `services/fx/dks/module.toml [targets]` is derived from the capability, not hand-listed (`:16-18`).
- A module with `[[fx]]` for a device with `fx = "none"` is refused by the packer naming module, device and capability (the checker of R3; today it is the effect-count check at `register.rs:698-702` and a load failure). A module whose routes allow only `DK_ROUTE_SEND` on a device with `send_slots = 0` or no send block is refused the same way. A module that allows master and send on that device runs on the master by declaration, and `module:check` prints that it does. The sum over loaded modules (the second send effect against one cell) stays a ledger claim at load (`fx.send_rows` in the header, `wants.rs`; the lease at apply is the backstop), refused with a message and a visible state, not "stays on the master".
- Knob count: `dk_fx_page_add_param` past 7 is one error code at the call (`FX_KNOBS` from device-independent SDK data), and `module:check` reports "effect ASC: page has more than 7 parameters (name of the eighth)" with the module and effect, not a commit code. The collection stays one pooled size, so the failure is the call's, never the commit's [inferred: `builder.rs:121` is why it differs now].

## 7. The Syntakt

Service shape 2.10 decision 3 says "fx is unsupported on st until the FX host model exists". What this model changes: **unsupported becomes a declared state with one place to change.**

- **Now (0.5 day):** `fx = "none"`, the build and pack refusals of section 6, and `FxSlotsFacet` having no st impl at compile time (the service is not in st's build). The Syntakt has no SHARC, no kit-array facts (`[fx]` absent), and no fx service file; none of that is read as "bound or no-op".
- **What real FX would take [inferred]:** the Peer impl of four facets, with the stock pieces unknown on OS 1.42: (1) the kit object's effect values, their persistence and the page list (all the `[fx]` facts of `digitakt-ii.toml:242-300`; none measured on st, finding 138 is the place to look first); (2) a link to the effect: the peer CPU is the DSP, so `FxLinkFacet::push` is a peer lane message, and the effect itself is peer code, not a `.dkm` DSP section (`modules/fx/digikit/ascend/module.toml:28-31` is SHARC-only: `devices = ["dt2", "dn2"]`); (3) the sites: `docs/plans/signal-chain-model.md:164` P2 gives st a `Track` site at the voice hook and P5 the MAIN send and master sites, 5 to 12 days there, confidence 30 to 70 percent, with the headroom (`fx_budget`) unmeasured. The `[chain]` of `devices/syntakt.toml:622-625` has no route and no row for this reason [read].
- Under this model the st work is "implement the Peer facets and fill `[fx]`/`[fx.roles]`"; no module and no service logic changes. That is the change: the cost of the fourth device is the facets, not a second path.
- **Recommendation:** stay on `none` until the signal-chain P2 track insert exists and its peer budget is measured; the facets make that a data and impl change then. No st-specific design here beyond that.

## 8. Tests

- **Contract suite per facet** (service shape R5, 2.5): generic over the trait, run against the Sharc impl over `FakeCore` (the fake exists, `services/fx/tests/`) and against a second impl so the suite is really generic: a small in-memory fake with different numbers (one cell, two rows), as `bind_facts` already allows for host tests (`fxpage/table.rs:269`). Each declared capability works; an absent one returns `FxError::Unsupported`, nothing else.
- **Unit tests of the rules** (no firmware): value kinds against their curves and formatters (`dkcontrols`, with the Ascend knob 0.04..0.30 as a case), roles lowering to the right row and page, the builder refusals (eighth knob, role the device lacks), the packer refusals per (module, device), `module:check` messages. Every behaviour of section 1 gets one test at this level; none of them is a device test.
- **Device tests, one per behaviour on every device that has it** (R6): a knob steps by its kind (turn), shows its text (draw), MIX and send sit where the role map says, kit save and load keep the values, a send effect routes. They exist today as `fx-kit-persist`, `fx-track-route` and the shot link test (`services/fx/README.md` state table); they move to `devicesOf('fx')` so they run on dt2 and dn2 and on st only when its capability changes. The firmware-visible facts they assert: the shown text and the stock kit round trip. Turn feel (counts per step) is a unit test of `dkcontrols`, not a device test.
- **Selection:** `mise run test:changed` names the proof; this document does not change the gate.

## 9. Migration

Order and status of the `fx` work are held by [the extensible architecture plan](../plans/extensible-architecture.md), Phase 3; this section keeps the scope of each.

One PR per step; device proof once per PR at the end (service shape 2.9).

| Step | Scope | Estimate | Confidence |
| --- | --- | --- | --- |
| 0. Reads | The FX view's encoder entry and a text hook (`firmware-query`); is the stock FX array p-lockable or LFO-reachable; confirm the Ascend RATE shows a percent number on a device | 1 day | medium |
| 1. Facets, no behaviour change | The four facets over the current code, `device_facts` as `FxSlotsFacet`, contract suites, `fx` capability and `validate`, `fx = "none"` for st, packer refusals, the knob-count message in `module:check` | 3 days | medium: `fxpage/` and `fxsend/` read a 64-word table by offset (`table.rs:135-238`) and the symbols are named statics by design (README state table), so the split is by facet, not by moving state |
| 2. Roles and kinds in the SDK | `role` and the kind set in `dk_fx_*`, `[fx.roles]`, `sdk/decl` and generated headers, the two shipped modules move, SDK fx MINOR | 2 days | medium-high |
| 3. Draw | the value-labels platform side used by fx, `dk_fx_param_set_choices`, kinds' formatters; absorbs the plan's phase 4 (1.5 days) | 2 days | medium: depends on value-labels phase 1 landing and on the `pf_label_fmt` read |
| 4. Turn | `ParamTurn` owner with `dkcontrols` per row, the hook (anchor from step 0), save of motion state over reload as machines does (`carry`) | 3 days | low to medium until step 0 finds the anchor |
| 5. Route and send amounts | only if step 0 finds a p-lock or LFO path: move the amount to a kit-side store (`ValueStore::Kit`) | 2 to 3 days | low; **[open]** |

About 10 to 11 days without step 5. Payoff: the class of faults in section 1 (silent drop, late failure, two value kinds) goes, FX knobs can have times, levels and labels, and the Syntakt state is one capability. Confidence in the payoff is medium: the draw and turn halves depend on the reads in step 0. Recommendation: do steps 0 and 1 and stop for a review; step 1 is the part facet step 3 (service shape 2.9) needs.

## 10. Decisions (agreed 2026-12-16)

Each recommendation below is the decision.

1. **Own turn and draw in the fx service, like machines.** Recommend yes, draw first (step 3, via the value-labels formatter) and turn after the anchor is found (step 4). If the turn anchor cannot be found, keep the stock turn and own the text only.
2. **Value kinds: `Percent`, `Bipolar`, `Level`, `Time`, `Choice`, with the raw s16 0..0x7f00 storage kept.** Recommend yes: no kit migration, no DSP change; a kind is a curve and a formatter.
3. **Roles: `mix`, `send` now; `level` and `time` named but added when a module needs them.** Recommend this, with MIX becoming a declared parameter (default kept implicit, so Ascend and Freqshift need no change).
4. **A send-only effect on a device with no send cell is a build failure per (module, device); a master-and-send effect runs on the master by declaration, with a `module:check` line.** Recommend yes. The cross-module sum stays a load-time refusal with a visible state.
5. **Route and send amounts in p-lock or LFO.** Recommend investigating only (step 0): the send amount is outside the kit by necessity (the sound loader zeroes it, `digitakt-ii.toml:266-269`), and "FX knobs are not lockable" may be stock behaviour. Do not design a path before the read.
6. **Syntakt: `fx = "none"` now, declared and refused at pack; real FX only after signal-chain P2 and a measured peer budget.** Recommend yes; this model changes only that the later work is facets plus data.
7. **One shared turn owner for machines and fx (`ParamTurn` over `dkcontrols`) when the FX anchor is the machine page's; two hooks if it is not.** Recommend deciding after step 0; prefer one owner.
8. **Order: facets first (step 1), then roles and kinds, then draw, then turn.** Recommend yes, and stop for review after step 1.
