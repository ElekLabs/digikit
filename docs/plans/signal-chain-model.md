# Signal chain model: stages, sites, routes, placements

Status: agreed with Em 2026-12-11 (decisions in section 9). P1 in progress. Marks as in AGENTS.md ([read] seen in the tree or the inputs, [inferred], [open]).
Today no product code uses `dkchain`: only `packages/patchkit-gen` links it (it generates `ports/bindings/chain`, `git grep dkchain`). The
[extensible architecture plan](extensible-architecture.md) makes `fx` its first user (Phase 3, PR 3a: the route decision only). The model then grows one reader at a time: a picture of the signal path in the workbench, then filters (Em, 2026-12-21). The boundary between this crate and the service registries is decision 9 below.
Inputs: `st-fx/design.md`, `st-fx/sites-and-headroom.md`, `st-preamp/design.md`, and a read of `services/fx/src/fxsend/route.rs`,
`sdk/sdk.toml`, `devices/{digitakt-ii,syntakt}.toml`, `ports/fw/dsp/fx.toml`, `docs/plans/sdk-versioning-by-service.md`, `docs/design/device-data.md`.
I did not read `docs/ARCHITECTURE.md` or the `check:layers` config: where the crate sits in the layer list is [open] (section 4).

## 0. What is wrong today, in three lines

- "Where may an effect run" is spelled four times with different numbers: SDK `DK_ROUTE_MASTER=1, SEND=2` (bits), record flags
  `FXF_NOMASTER/FXF_SEND/FXF_DEFAULT_SEND` (negative logic, `route.rs:11-48`), setting `fx/route/<id>` and row word 18 (0 master, 1 send), and
  `sharc-rig-kit/src/fx.ts:66` (0, 1) [read]. The settings reader (`saved_route`) hand-maps between them.
- "What the device offers" is two counts (`fx_slots`, `send_slots`) plus `[fx] send_indices`; the *places* (hook, send sites, buses) are only in
  `ports/fw/dsp/fx.toml` comments and in `fx.s/fxsend*.s` literals [read]. Nothing says the Syntakt has a track site and two MAIN send sites.
- No noun for "the stage a thing attaches to", so each new device or site (Syntakt track tap, the voice hook moving 0x40000abe -> 0x40000a36) is
  edited in several unrelated places.

## 1. The nouns (small set: eight)

| Noun | Is | Owns | Verbs | Invariants | Where |
| --- | --- | --- | --- | --- | --- |
| `Route` | the vocabulary: `Master`, `Send`, `Track` (later `Voice` for machines? no, see 8) | its numbers: `bit()` for masks, `wire()` for row word 18 / setting byte, `name()` | `from_bit`, `from_wire`, `mask_of(&[Route])` | one definition; enum, `#[non_exhaustive]`; values never reused | `packages/chain/src/route.rs`; **generated** into `sdk/include/dk/gen/` and TS |
| `Bus` | a named signal carrier between stages: sample format (`q31`, `q23`, `f32`), layout (`planar`, `interleaved`, `lanes`), channels, frames per block | its format | `format()`, `compatible(&Bus)` | frames equal across a Chain (32 on st, 64 floats on DT2: [read]) | `bus.rs` |
| `Stage` | one step of the stock signal path: `id`, `cpu` (`sharc`, `main`, `peer`), `reads: Bus`, `writes: Bus`, `in_place` | identity and order position | `id()`, `cpu()` | ids unique; each stage reads a bus an earlier stage wrote | `stage.rs` |
| `Site` | a point where digikit may take over or tap: binds to a Stage boundary and to a ports/fw anchor name; has `context` (`isr`, `task`), `bus`, `cpu`, `budget` key | the binding (anchor *name*, never the address), the buffer format seen there | `anchor()`, `bus()`, `cpu()`, `supports(Route)`, `budget()` | anchor name must resolve in `ports/` (checked by patchkit gen, not by the crate); a Site serves exactly one Route set | `site.rs` |
| `Chain` | a device's ordered stages, buses, sites and slot pool | all of the above, immutable after `Chain::build` | `build(data) -> Result`, `site_for(Route)`, `routes()`, `stages()`, `slots()` | validation in `build` only: unique ids, site stage exists, bus formats match across the site, `Track` site is on a `lanes` bus, send_slots <= total | `chain.rs` (+ `chain/build.rs` when it grows) |
| `Slots` | the effect row pool: `total`, per-route `limit` (send <= total) | counts | `limit(Route)`, `fits(Route, used)` | folds `fx_slots`, `send_slots` | `slots.rs` |
| `Placement` | one decided attachment: (effect id, `Route`, `Site`, row index, amounts) | value only, no state | `route()`, `site()`, `row()`; `with_route(Route) -> Placement` | a Placement is valid for its Chain by construction (only `Planner` makes one) | `placement.rs` |
| `Planner` | the pure decision: given a Chain, the effects present (id, allowed mask, default, saved choice) and the rows in use, produce Placements or a refusal | nothing (stateless fns on `&Chain`) | `route(&Reach, &Wish, &Used) -> Result<Route, Refusal>` (the pick of the route, from a `Reach`: the routes served and the row pool), `place(&Chain, &Wish, &Used) -> Result<Placement, Refusal>` (the route, then row and site), `effective_routes(&Reach, allowed)` | refusals are a closed enum: `NoSite`, `NoSlot`, `RouteNotAllowed`, `Budget` | `planner.rs` |

Runtime owner, device side only, not in the model crate: `Attachment` (`services/fx/src/attachment.rs`), section 5. `Wish` = what a module asked
for (`allowed`, `default`, optional saved route); a small input struct in `planner.rs`'s neighbour `wish.rs`.

Justification of the cut. `Route` is the only noun that crosses ABI, so it alone is generated. `Site` is the thing the porting work touches and the
thing that moves (0xabe -> 0xa36), so it is separate from `Stage`, which is stable. `Slots` is not folded into `Site` because DT2's rows are one
pool shared by master and send sites (`fx_slots=3`, `send_slots=2`). `Placement` and `Planner` are split so "swap master -> track" is a value change
(`with_route`) tested without any backend. No `Graph`, no `Edge`, no `Node` trait: the Chain is a vector in order.

## 2. Data: a `[chain]` table in `devices/<stem>-chain.toml`

The table sits in a file of its own, `devices/<stem>-chain.toml` (the chain of device `<stem>`, as `-keys.toml` and `-leds.toml`); the file has no `[device]` table, so device scans skip it.

Rule fit (device-data.md): facts in the device file, addresses stay in `ports/fw` (`ports/fw/peer.toml`, `dsp/fx.toml`); the table holds
anchor *names*. Code branches on the table's content (what routes a chain offers), never on a device id. Counts `fx_slots`/`send_slots`/`send_rows`
stay where `core/rows` reads them in phase 1 and become derived (`patchkit gen` checks `send_rows >= slots.send`) in phase 4; `[fx] send_indices`
stays (it is firmware parameter storage, not chain).

```toml
[chain]
frames = 32                       # block; DT2/DN2: 64 [read: fx.ts, 16 x 64 floats]

[[chain.bus]]  id = "lanes"   format = "q31" layout = "lanes"       channels = 1   # 8 x 32, 0x80003840 + 0x80*v [read]
[[chain.bus]]  id = "ring"    format = "q23" layout = "interleaved" channels = 2   # converter ring half, main L = word 5, R = word 3 [read]
[[chain.bus]]  id = "mix"     format = "q31" layout = "interleaved" channels = 2   # 0x8000dad0.. [read]

[[chain.stage]] id = "voice"  cpu = "peer" writes = "lanes"                   # machine render
[[chain.stage]] id = "filter" cpu = "peer" reads = "lanes" writes = "lanes"
[[chain.stage]] id = "amp"    cpu = "peer" reads = "lanes" writes = "lanes"
[[chain.stage]] id = "mixer"  cpu = "main" reads = "lanes" writes = "mix"     # FUN_4008f242, one call per block
[[chain.stage]] id = "delay"  cpu = "main" reads = "mix"   writes = "mix"     # stock send effect
[[chain.stage]] id = "reverb" cpu = "main" reads = "mix"   writes = "mix"
[[chain.stage]] id = "main"   cpu = "main" reads = "mix"   writes = "ring"    # master level, DC block

# Sites: stage boundary + ports anchor name + routes it can serve + context + budget key
[[chain.site]] id = "voice"  before = "voice"  anchor = "cf.peer.site.voice_call"  serves = ["voice"]  cpu = "peer" context = "isr" budget = "voice_budget"  # 0x40000a36 after st-preamp
[[chain.site]] id = "track"  after  = "amp"    anchor = "cf.peer.site.fx_tap"      serves = ["track"]  cpu = "peer" context = "isr" budget = "fx_budget"     # 0x40000abe [open] fx_budget value
[[chain.site]] id = "delay"  around = "delay"  anchor = "cf.mixer.site.delay"      serves = ["send"]   cpu = "main" context = "isr" budget = "main_budget"   # 0x4008f8a0
[[chain.site]] id = "reverb" around = "reverb" anchor = "cf.mixer.site.reverb"     serves = ["send"]   cpu = "main" context = "isr" budget = "main_budget"   # 0x4008f9ca
[[chain.site]] id = "master" around = "mixer"  anchor = "cf.mixer.site.master"     serves = ["master"] cpu = "main" context = "isr" budget = "main_budget"   # 0x400a5046, ring words
# [open] master on the pre-master bus (0x4008fc68) vs the ring: sites-and-headroom offers both; pick one when P4 starts. Analog tracks 9..12 reach master only.

[chain.slots]  total = 2   send = 0                              # phase 1: track only; send once P3 lands (send = 1..2 later)
```

Syntakt send is peer-or-MAIN [open]: the st-fx peer approximation (mono wet on lanes) would be a *different Site* `send_lanes`
(`after = "amp"`, `serves = ["send"]`, bus `lanes`) next to the true MAIN ones; the Planner picks by order in the table, so choosing
approximation vs true send is a data edit. Both Sites can be declared with only one `enabled = true` [inferred, small].

DT2 (from existing data; the DN2 table is the same shape with its own anchors):

```toml
[chain]
frames = 64                                                       # [read: fx.ts 64 floats] [open] confirm the DN2 value
[[chain.bus]] id = "tracks" format = "f32" layout = "planar" channels = 16   # 16 track buses x 64 floats, 0x252df8, 0x100 apart [read: fx.toml]
[[chain.bus]] id = "master" format = "f32" layout = "planar" channels = 2
[[chain.bus]] id = "return" format = "f32" layout = "planar" channels = 2    # FX return bus 0x254778 [read]
[[chain.stage]] id = "tracks"  cpu = "sharc" writes = "tracks"
[[chain.stage]] id = "sends"   cpu = "sharc" reads = "tracks" writes = "return"   # the send driver, sums by 16 one-byte amounts
[[chain.stage]] id = "master"  cpu = "sharc" reads = "tracks" writes = "master"   # FUN_1c207b, mixes the return (I5 literal)
[[chain.site]] id = "master" around = "master" anchor = "dsp.fx.fn.entry" serves = ["master"] cpu = "sharc" context = "task" budget = "fx_cost"
[[chain.site]] id = "send"   around = "sends"  anchor = "dsp.fx.hook.send" serves = ["send"]   cpu = "sharc" context = "task" budget = "fx_cost"
# the slot-bus / track-bus / return-bus literals of fx.toml stay as `ports` value anchors: the Chain names the Bus, ports names the address [open: do ports value anchors move under bus entries? no, keep]
[chain.slots] total = 3  send = 2
```
Gaps [open]: DT2 has no `Track` site (none declared, so the Planner refuses it: that is the statement "no track insert here"); the master and send
Sites share one SHARC hook today (`dsp.fx.fn.entry` calls both stages), so `site_for(Master)` and `site_for(Send)` bind to the same
anchor on DT2 but to different anchors on Syntakt. The Chain does not hide that: a `Site` has an anchor, two Sites may share one, and
patchkit applies each anchor once. DN2 anchors (FUN_1c1f1e) are in fx.toml but comment says "not wired yet" for the send on DT2/DN2 history: [open] verify state.

### 2b. Attach points move inside their stage (F5, decision 10)

Today `[[chain.site]]` is a separate table that names its stage (`stage = "sends"`). F5 moves it into the stage as an `attach` key, so a site
cannot name a stage that is not there and the bus needs no repeat:

```toml
[[chain.stage]]
id = "sends"
cpu = "sharc"
reads = ["tracks"]
writes = "return"
attach = { route = "send", anchor = "dsp.fx.fn.send", context = "task" }
```

Where each field of today's `[[chain.site]]` (`devices/*-chain.toml`, `packages/chain/src/site.rs`, `load.rs`) goes:

| Field | Goes to | Note |
| --- | --- | --- |
| `id` | dropped; the attach point is named by its stage id | [open] DT2 and DN2 call the send site `send` on the stage `sends`; the generated bindings and `render.rs` print the site id, so their output changes name. A `Placement` stores the site index, not the id |
| `stage` | implied: the stage that holds the `attach` key | |
| `anchor` | `attach.anchor` | a name in `ports/`, never an address |
| `serves` | `attach.route` | still one route per attach point |
| `context` | `attach.context` | required, no default: it is a firmware fact. Only `render.rs` reads it today; nothing decides on it yet |
| `bus` | default: the bus the stage writes; `attach.bus` may name one of the stage's reads | both real sites (`send` on `return`, `master` on `master`) are the written bus. `Chain::build` still checks the bus is one of the stage's reads or its write |
| `budget` | `attach.budget` | optional number; the planner reads it (`planner.rs:51`) and refuses with `Budget` |

[open] The sketch cannot express a stage with two attach points (for example one stage serving `master` and `send` at two anchors). No device needs
it: the real data has one attach point per stage, and the DT2 master function is already split into the stages `sends` and `master`. If a stage ever
needs two, `attach` becomes an array of tables; do not add it before then. [open] The older `before` / `around` / `after` boundary words of
section 2 are not in the real tables (a site binds to a stage as a whole) and stay out.

## 3. Route vocabulary and generation

One source: `packages/chain/src/route.rs` (enum with explicit discriminants). Generated from it (a `chain gen` bin run by `patchkit gen`,
checked by `patchkit gen --check` and the existing `devdata.rs`-style test, like other bindings):

| Output | Content | Replaces |
| --- | --- | --- |
| `sdk/include/dk/gen/route_consts.h` (+ `sdk.toml` consts section regenerated or the two consts become `source = "chain"`) | `DK_ROUTE_MASTER=1, DK_ROUTE_SEND=2, DK_ROUTE_TRACK=4` as plain `enum` constants, no macros | the hand-written pair in `sdk/sdk.toml:227-228` |
| `ports/bindings/chain_<dev>.rs` (const `Chain` table, `no_std`, fixed arrays) | stages, sites by name, slot counts, `ROUTES` mask | per-device reads of `fx_slots`/`send_slots` in `services/fx` and `core/rows` |
| `packages/chain/gen/chain.json` per device -> `sharc-rig-kit/src/chain.gen.ts` | route wire numbers, slot counts, bus ids | `ROUTE_MASTER/ROUTE_SEND` in `fx.ts:66-67` |
| `.inc` for SHARC asm (`fx.s`, `fxsend*.s`): slot counts and `ROUTE_*` row-word values only | counts that are literals today | **buses and addresses stay in asm**: asm remains the owner of layout, the model only supplies counts [inferred, keeps the framework small] |

Wire numbers. Two encodings stay, both generated, never typed: `Route::bit()` (1, 2, 4: masks in the SDK, `dk_fx_set_routes(allowed, default)`) and
`Route::wire()` (0 master, 1 send, 2 track: setting `fx/route/<id>` byte, SHARC row word 18, rig). Existing values keep their numbers, so stored
settings and rows are unchanged.

Versioning (docs/plans/sdk-versioning-by-service.md section 4, 0.x): `DK_ROUTE_TRACK` is a new constant = **PATCH** of the `fx` service surface.
A module that sets it requires that PATCH as its minimum (registration floor), so an older runtime refuses it with the normal floor error rather
than misplacing it. Changing the record flags word (FXF_*) to a plain `routes` mask is a record-layout meaning change = **MINOR**; do it once,
in phase 4, with the repack (Em's rule: clean breaks while few modules). Until then `FXF_TRACK` is added as a new bit (PATCH). No macros anywhere:
enum constants and generated structs only.

## 4. Layering and who consumes what

`packages/chain` (crate `dkchain`): pure Rust, `#![no_std]` + optional `std` feature for the loader/generator, no I/O, no firmware, no device names,
no dependency except `core`. Two faces:

1. **Model + Planner** (`Chain`, `Planner`, ...): used on device by `services/fx` (decide the route of each effect row at load and on setting
   change; replaces `routes_of`, `saved_route`'s mapping and the allowed/default masks) and at build time by `patchkit` pack and
   `module:check` (refuse a module whose `[fx]` routes the target offers none of) and by `devgen`.
2. **Loader** (`std` only, `chain/load.rs`): reads a chain file (`from_chain_toml`; a file without `[chain]` is an error) into `Chain`; used by `patchkit gen` and by tests. The
   device-side crate never parses TOML: it links the generated const table (phase 1 picks fixed arrays, max 8 stages/8 sites/4 buses).

TS side gets generated data only (JSON/TS from the loader), not a port of the Planner: a TS test that needs a placement calls the rig, which is
route-blind already. Layer: leaf below `services/` and `packages/patchkit`, above nothing; `check:layers` rule to add: `packages/chain` imports no
repo crate [open: confirm ARCHITECTURE.md layer names]. Device-literals: the table adds no device id outside `devices/`.

Unit tests (pure, beside code `#[cfg(test)] mod tests;`, level `test`, no artifacts):
- `chain/tests.rs`: build rejects dup ids, a site on a missing stage, a `Track` site on a non-`lanes` bus, `send > total`; accepts the three real device
  tables (loaded through the loader from `devices/`, the one fixture-free check that the data and model agree).
- `planner/tests.rs`: "an effect declaring only Track on a chain with no track site -> `Refusal::NoSite`" (DT2); "Master|Send allowed, default Send,
  chain without send site -> Master with the default honoured" ; "swapping Master -> Track changes only `Placement::route`/`site`, the row and amounts are
  equal" ; "saved route not allowed -> default" (the `saved_route` rule now pinned by value, not by a device test); "slot exhaustion per route";
  "wire/bit round trip for every Route".
- Not tested: generated file freshness, TOML key spelling (gate commands per AGENTS.md).

## 5. Lifecycle: attach and detach

`services/fx` owns the runtime half. `Attachment` (one per effect row) holds the current `Placement` and a state enum `Detached | Attached`; the
backend per Site is a trait `SiteDriver` implemented by `SharcRows` (today's `dsp/part.rs` claim/release on `core/dsp-link` rows) and later `PeerLanes`
(`DspHost::effects()`), chosen by what the Site's `cpu` is and whether the host part is non-NULL, never by device name.

- `Attachment::attach(&mut self, p: Placement, drv)`: idempotent (same placement -> no-op), different placement -> `detach` then attach, so a route
  change is one verb. `Attachment::detach(&mut self, drv)`: idempotent, always leaves the row zeroed (as `DspPart::clear` does now).
- Module load: the builder (`dk_fx_add`, `dk_fx_set_routes`) records the `Wish`; after the record rule runs, `Planner::place` yields the `Placement`;
  `attach`. Unload: `detach`, slot returns to `Used`. Reload (the existing service reload and State carry): the carried state is the *saved route
  setting and row index*, not the Placement; reload recomputes it, so a changed chain table (a swapped site) needs no migration.
- Runtime state lives only in `services/fx` State (rows used, per-row Attachment, amounts), as today. The model crate has none; `Chain` is `const`.
- The patched sites themselves (the hook words at the anchors) are owned by patchkit/platform modules, not by Attachment: attach never patches
  code, it only claims a row behind an already-installed site. That keeps the interrupt-level-site-is-a-platform-table rule from the digikit-service skill.

## 6. Migration path

| Phase | Work | Effort | Payoff | Confidence | Risk |
| --- | --- | --- | --- | --- | --- |
| P1 | `packages/chain`: Route, Bus, Stage, Site, Chain, Slots, Placement, Planner, loader, unit tests; `[chain]` for st, dt2, dn2; `chain gen` for `route_consts.h` and Rust consts with `--check`; no consumer yet | 2-3 d | the model exists and is proven against all three real tables | 85 % | scope creep into a framework |
| P2 | **Syntakt track insert on the model**: the st-fx P1 work uses `Chain::site_for(Track)`, `Planner::place`, `Attachment` + `PeerLanes` driver from day one; `DK_ROUTE_TRACK` + `FXF_TRACK` (fx PATCH); `fx_slots = 2` comes from `[chain.slots]`. Sequence after the st-preamp move so `track` anchors at 0x40000abe and `voice` at 0x40000a36 (a data change if the order flips) | adds 1 d over the 5-7 d of st-fx P1 | the st FX build never grows device code; the "swap voice hook" change becomes one anchor line | 70 % (st-fx's) | the peer budget/headroom (`fx_budget`) is unmeasured |
| P3 | DT2/DN2 `services/fx` onto Planner: `routes_of`, `saved_route`, `routing.rs` choose through `Planner` + `Route::wire/bit`; SHARC row word 18 via generated `ROW_ROUTE_*`; behaviour identical | 2-3 d | one decision owner; the 3 duplicate encodings reduce to generated ones | 80 % | silent change in default/saved precedence; proof: existing fx-routes device tests on dn2 + dt2 (batched one run), `trace_compare` before/after per AGENTS.md |
| P4 | Delete duplicates: hand-written `sdk.toml` route consts, `fx.ts` consts, `FXF_NOMASTER/SEND/DEFAULT_SEND` -> `routes` mask byte (fx MINOR + repack), `fx_slots/send_slots` read from `[chain.slots]` (counts removed from `[digikit]`), `.inc` counts | 2 d | single source; lint can fail a second spelling | 75 % | one module repack wave |
| P5 (only if wanted) | Syntakt send/master Sites (MAIN hooks) as data + drivers, per st-fx P3/P4 | per st-fx (5-12 d) | uses the same model | 30-50 % | MAIN ISR headroom |

Total model overhead beyond the work already planned: about 7-9 days, of which P2's share is 1 day. If Em wants the smallest cut: P1 limited to
Route + Chain + Site + Planner (drop Bus/Stage typing, keep them as strings) and P2 only; P3/P4 later [inferred; Bus/Stage typing is what lets the
loader reject a Track site on the wrong bus, so cutting it loses that check].

## 7. What NOT to model

- No audio graph, no routing matrix, no per-sample or per-block scheduling, no effect ordering within a route (slot order stays as today).
- No addresses, no instruction words, no register conventions: those stay in `ports/fw` and the asm/C hooks.
- No SHARC bus layout in the Chain beyond a name and format (asm owns it); no generic "Hook" trait for platform modules.
- Machines/voices are not Routes: the voice host keeps its own contract (`VoiceHost`); `Site` `voice` exists only so its anchor lives in the same table.
- No runtime reconfiguration of the Chain, no plugin-defined sites, no CPU-cost model beyond one `budget` key naming an existing `[adapter]` value.
- No `types.rs`/`utils.rs`: files are as listed in section 1.

## 8. Open questions for Em

1. Name and place: `packages/chain` (crate `dkchain`) as a leaf crate under `packages/`, or inside `packages/patchkit` with `services/fx` depending on patchkit's data? (I recommend the leaf crate: services must not link patchkit.)
2. Is `DK_ROUTE_TRACK = 4` (PATCH, new constant) acceptable now, with the FXF_* flags break deferred to P4, or do you want the one MINOR break (routes byte) in P2 so the st modules are born on the final record layout (cheaper: no second repack)?
3. Syntakt send: model the peer approximation as its own Site (`send_lanes`) next to the true MAIN sends, or declare only true sends and keep `send = 0` until MAIN is proven?
4. Master site on the Syntakt: pre-master bus (before the master level) or the converter ring (post-master, Q23)? It fixes the `Bus` format of that Site.
5. Are the track-site and MAIN-site anchors to be declared in `ports/fw/peer.toml` and a new `ports/fw/mixer.toml` now (names only, unused until P5) to keep the `[chain]` table complete, or only when used?
6. May `[chain.slots]` replace `fx_slots`/`send_slots` in `[digikit]` at P4 (core/rows `limit = "fx_slots"` then reads the chain), or do the row layouts stay count-keyed?
7. OK to leave SHARC asm owning buses and addresses, and generate only counts and route numbers into it?

## 9. Decisions (Em, 2026-12-11)

1. Leaf crate `packages/chain` (crate `dkchain`); services must not link patchkit.
2. The FXF_* flags become a plain routes byte (fx MINOR, one repack) in P2, so the Syntakt effects modules are born on the final record layout. `DK_ROUTE_TRACK` arrives with it.
3. Syntakt sends: true sends only; no peer approximation Site.
4. Syntakt master site (pre-master bus or the ring): decided when P5 starts; lean towards the DT2's post-master behaviour.
5. Anchors are declared only when used; a `[chain]` table lists only sites that work, so a missing site means "not here".
6. `[chain.slots]` replaces `fx_slots`/`send_slots` in P4.
7. SHARC asm keeps buses and addresses; only counts and route numbers are generated into it.
8. A stage reads a short fixed-size list of buses, checked in `Chain::build` (each bus read was written by an earlier stage), so the DT2 and DN2 `master` can read the track buses and the return; it lands when something reads it. Whether the Syntakt `main` reads anything besides `mix` is [open]. (Em, 2026-12-16)
9. Registries own identity, the chain owns placement. A service registry (`MachineRegistry`, `ShapeRegistry`) says what a member is and which firmware number it has, loaded or not; the chain says where in the audio it can go on this device and is fixed after `Chain::build`; the runtime says whether it is loaded and is the one registration path (the `Records` trait). Nothing registers through the chain. A module kind that processes audio may later name its stage and ask the chain whether the device has it, only when a second kind needs a placement choice (today only fx does; likely triggers: filter machines, a per-track insert). (Em, 2026-12-16)
10. The smaller F5 data change. Beside decision 8, attach points move inside their stage (`attach = { route, anchor, ... }`, section 2b); the bus of an attach point defaults to the bus its stage writes. Out of scope until a per-track insert is built: finer modelling of the signal path, a generated diagram, any graph type. The format stays TOML and addresses stay in `ports/`. (Em, 2026-12-16)
