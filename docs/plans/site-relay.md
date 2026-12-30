# Unified site interface (site relay)

Status: proposed, 2026-12-04. Decision owner: Em. First user: services/sequencer (finding 194).

## 1. Goal

One ColdFire interface between card-loaded services and firmware sites that run after boot, in every context (task, UI, above-UI, interrupt), reloadable, with no reflash per new site. One core flash adds it. After that a new site is port data plus a service.

Non-goals:

- Boot-time and before-card sites.
- SHARC sites.
- Firmware-read data tables (rows tables, lfo_waves).
- Migrating existing services.

## 2. Today

| Mechanism | Example | Flashed per site? | Reload |
| --- | --- | --- | --- |
| 1. Task, UI and above-UI `[[hook]]`, runtime-patched, jumps into service code | services/lfo/dks/module.toml:39-50; machines frametype above_ui, services/machines/dks/module.toml:174-178 | no | yes, by parking tasks (runtime/core/.../package/loader/install.rs:70-135) |
| 2. Interrupt `[[hook]]` (ports/fw/README.md:74) | No service uses one today. The only interrupt hook is Syntakt gain_index, owned by the flashed core/rows module (ports/fw/machine.toml:949-968, runtime/platform/rows/module.toml:954-958) | no | no: E_BOOT_ONLY (provider_reload.rs:106-139) |
| 3. Platform table with a bespoke walker | key_subscribers: runtime/platform/input/module.toml:85-94, keys/src/subscribers.rs, keys/src/key_walk.rs; lfo_waves: runtime/platform/lfo-table/module.toml:148-157 | yes | yes, rows (tables/masked_rows.rs, platform_table/take.rs) |
| 4. Pointer-slot stub `op = "stub"` + `[[slot]]` | docs/PATCHING.md:514-526; patchkit prim.rs cf_guarded_stub | yes | yes, slot words |
| 5. Direct data or function access via ports/fw anchors and FwMem | runtime/core/abi/src/mem.rs | no | n/a |

Observation: mechanisms 1-4 are one idea (site, resident code, owner-swapped pointer) built four ways. Today's rule (docs/ARCHITECTURE.md:135) sends interrupt-level sites to a flashed table. The reasons recorded are site-specific (boot, before card, SHARC; finding 158), not inherent to interrupts.

## 3. Design

### 3.1 Pieces (the one core flash)

a. A relay pool in resident core memory, allocated from the firmware heap at boot. The entry count is the fixed `relay_sites` (16, `sdk/sdk.toml` limits), with a row pool of `relay_rows` (32) beside it (3.12).
b. One generic stub template.
c. A loader relay install path.
d. The rows live in the pool entries: the descriptor of each entry holds one masked 32-bit word written by the loader (filled on start, zeroed on stop), like slot words. There is no relay row table kind.
e. A ports/fw hook flag `relay = true`, stored as port-file site flag bit 3, and patchkit support for it. The tail is a recipe decided by patchkit and carried in the port file; the runtime builds it at claim (3.2.1).

### 3.2 Site declaration

A port `[[hook]]` in ports/fw carries `relay = true`, `context`, `regs` and the `site` anchor (mode `replace`, cpu cf; no `stock`, `patch`, `exits` or `handler`), and optionally `consumes = true` (3.5). `relay` implies `tail = true`: the port file lists the site as kind `tail` with flag bit 3 set. The tail of a relay site is not a copy of flash: patchkit relocates the displaced instructions when it resolves the port (3.2.1) and the port file carries the result in its `TAILS` entry; the runtime copies it as it is. No .dks holds firmware bytes. A service binds with its ordinary `[[hook]]` in module.toml.

#### 3.2.1 Tail recipe

The port holds no firmware bytes, so a relay tail is not stored as bytes, not even the displaced instructions that are copied unchanged. The port stores a recipe of offsets and addresses; the runtime builds the tail from the live firmware when it claims the site.

`patchkit` decides the recipe at `port_resolve` time, from the user's firmware, with the `Relocator` (packages/patchkit/src/relocator.rs), the one owner of "what a displaced instruction becomes elsewhere" (the `before` hook tails of `docs/PATCHING.md` use the same decision and write flash bytes). It writes `tail` and `resume` to the committed port next to `len`, `kind` and `check`. A step is one of:

| Step (TOML) | Built tail |
| --- | --- |
| `copy <offset> <len>` | `len` bytes of the live site from byte `offset`, as they are |
| `jsr <address>` | `jsr abs.l` (`4EB9 <address>`) |
| `jmp <address>` | `jmp abs.l` (`4EF9 <address>`) |

The closed set that the `Relocator` turns into steps: an instruction with no PC dependence is a `copy` (neighbours merge); `jsr (d16,pc)`, `bsr.b`, `bsr.w` and `bsr.l` are `jsr`; `bra.b`, `bra.w` and `bra.l` are `jmp`. Every other PC-dependent instruction (`Bcc`, `lea` or `pea (d16,pc)`, `(d8,pc,Xn)` operands, `jmp (d16,pc)`) is refused with its address. The runtime adds `jmp.l` to the first byte behind the site after the last step, unless that step is a `jmp`. `resume` is the byte offset in the built tail after the consumed call (0 when the hook does not `consumes`). A tail longer than 80 bytes (`dkheader::TAIL_MAX`, the room of a pool entry) is refused. The sequencer's site (0x400d8200: `jsr (d16,pc)` to the builder, then `bra.b` to the argument cleanup) has the recipe `jsr 0x400d6982`, `jmp 0x400d821e`, `resume = 6` and builds `4EB9 400D6982 4EF9 400D821E`.

The port file packs the recipe in the `TAILS` item (`dkheader::TailRecipe`, 40 bytes: hash, resume, count, four steps of kind, offset, length, target), which only holds offsets and addresses. `TailBuild` (runtime/core/src/rs/src/package/loader/tail_build.rs) is the only code in the core that interprets the steps; it knows no instruction.

### 3.3 Install

The loader routes a relay-flagged hook through a pool thunk (`lea -4(%sp),%sp; movem.l %a0,(%sp); lea desc,%a0; jmp relay_shared`: no `move`, which would change the condition codes) to one shared stub in core. On the first fill of a relay row for a site, the loader patches the site with the existing install_gated path: check stock bytes, IPL 7 mask, `jmp.l` to the stub, dkrt_flush (install.rs:525-655, tramp.s:14-47). The site patch is owned by the core for the session and is never restored. With no rows, the stub runs the tail (stock behaviour) for a few cycles. The row is the descriptor word of the site's pool entry, a masked 32-bit write (filled on start, zeroed on stop), like slot words. Later fills (service reload) reuse the entry.

### 3.4 Stub

Save the site's live registers (from port data), build a SiteFrame {saved registers, entry SP}, walk the site's rows by policy, apply the resulting action, restore, then continue, return or retarget.

### 3.5 Callback contract

`fn(frame: &mut SiteFrame, arg: usize) -> Action`

| Action | Effect |
| --- | --- |
| Continue | Run the tail |
| Consumed | The service did the site's first instruction (a call): skip it and go on at the resume address with the service's `d0` (prototype). In a chain, also stop the chain |
| Return | Return from the patched function with D0 taken from the frame |
| Retarget | Jump to an address instead of the tail |

Typed per-site wrappers are generated from `sig`, so a service sees named arguments. This covers today's hook modes before, replace and retarget (ports/fw/README.md:57-60).

#### Callback and entry (as built; the full surface is section 8)

Frame and callback: `extern "C" fn(frame: *mut SiteFrame, arg: u32) -> u32`. `SiteFrame` is `d[8]`, `a[7]`, `ccr`, then `target` (68 bytes; `frame.a[0]` is the site's a0; `ccr` is a u32 whose low byte is the site's condition codes, and the callback may change it for any action that continues; `target` is what a Retarget goes on at). Word 68 is the stub's slot. The site's stack starts at `frame + 72`: at a function-entry site `frame + 72` holds the return address and the arguments follow at `+76`. Actions (raw codes `ACTION_*` in relay.s, `dkrt_abi::site_frame::{RETURN, CONSUMED, RETARGET}`): 0 = CONTINUE (the displaced instructions run through the tail), 1 = RETURN (registers and condition codes restored from the frame, d0 is `frame.d[0]`, return through the return address; valid only at a function-entry site, and the site's doc says whether it is), 2 = CONSUMED (registers and condition codes restored with d0 from the frame, the frame dropped, and the firmware goes on at the entry's `resume` address as if the call that the site starts with had returned). 3 = RETARGET (registers and condition codes restored with d0 from the frame, and the firmware goes on at `frame.target` instead of the tail). Any other value is CONTINUE. `resume` is always a valid address: for a hook that `consumes` it is the tail offset right after the relocated call (the tail's next instruction, here the relocated `bra`), for any other relay hook the start of the tail, so Consumed on a hook that does not consume behaves as Continue with d0 changed. The site's stack starts at `frame + 72`: at a call site (no return address) the first word is the first thing the caller pushed; `SiteFrame::stack_word(n)` is raw (n = 0 is the word at the site's sp) and the service's decoder (`TrigBuild::from_frame` for the sequencer) owns the layout. The callback can run re-entrantly and follows the interrupt rules (3.8). Condition codes are saved and restored by the stub, so a relay is safe at any site.

Pool entry (128 bytes, 16-aligned (the pool start is, so a cache-line flush covers an entry exactly), `RELAY_SITES` = 16 entries, then the row pool of `RELAY_ROWS` = 32 cells of 16 bytes, in one guarded block `RuntimeMemory` claims from the firmware heap at boot, `relay_pool` cells in `runtime/core/memory.toml`):

| Offset | Content |
| --- | --- |
| +0 | `4FEF FFFC` lea -4(%sp),%sp |
| +4 | `48D7 0100` movem.l %a0,(%sp) (pushes the site's a0) |
| +8 | `41F9 <desc>` lea desc,%a0 (desc = entry + 32) |
| +14 | `4EF9 <relay_shared>` jmp relay_shared |
| +20 | `4E71` nop padding up to +32 |
| +32 | head u32: the first row cell of the site, 0 = nobody owns it |
| +36 | policy u32: 0 single, 1 chain, 2 all (`RelayPolicy`, from the port flags at the claim) |
| +40 | tail u32: entry + 48 |
| +44 | resume u32: entry + 48 + the resume offset of the tail |
| +48 | tail bytes: the tail built from the recipe (at most 80, `dkheader::TAIL_MAX`), padding after |

The thunk avoids MOVE: `move.l %a0,-(%sp)` sets N and Z and clears V and C before `relay_shared` can save the condition codes, so the push is `lea` plus `movem.l`, neither of which changes CCR.

The entry owns the site's tail. At first install the loader reads the live bytes of the site (just compared with the port's `check` value) and `TailBuild` writes the tail of the port file's `TAILS` recipe into the entry, before the site is patched; `desc.tail` and `desc.resume` point into the entry. Nothing of the tail is kept in the port file's bss. The patch of the site outlives the port file, and a tail built from the live site after patching would capture our own `jmp`, so the tail is never built again (reuse writes the row only). A recipe that copies past the displaced bytes is `E_FORMAT` and a tail that does not fit the entry `E_RANGE`, both before any write. The flush covers the whole entry.

The stub (`runtime/core/src/cf/relay.s`) saves d0-d7/a0-a6 and the condition codes, stores the tail in the slot, walks the cells from `head` by the policy (a row cell: `next`, `row`, `arg`, `owner`, 16 bytes), and finishes with `rts` through the slot (CONTINUE, CONSUMED to `resume`, RETARGET to `frame.target`) or through the site's return address (RETURN). The thunk is written once and flushed (`dkrt_flush`) before the site is patched; start links a cell, stop unlinks the cells of the owner (the site stays patched and the entry kept), and a reload reuses the entry and puts a new cell at the service's callback-order place.

Owners in the loader (`runtime/core/src/rs/src/package/loader/`):

- `RelayPool` (`relay/pool.rs`) owns the site entries (base, entry count, stub address) and one claim per entry, stored as a `Slot` of plain integers (`addr` 0 is a free entry; `claim_at` decodes it to a `Claim { addr, len, ctx, policy }`), and the `RowPool` behind them. `locate(platform)` finds the block through the info table (`E_MISSING` when absent, `E_RANGE` for an unaligned pool) and is the only constructor (a host test of another owner builds one with the `cfg(test)` `test_at`). Verbs: `find`, `overlaps`, `join(addr, len, leaving)` (the entry of the same site, whose list a hook joins), `can_take` (`E_PLAN_FIT` for too few entries or cells, `E_PLAN_OWNER` for an overlap or a second owner of a `Single` site), `claim(platform, addr, len, ctx, policy, tail)` (writes the entry, no rows), `occupy(platform, id, owner, key, row)` (links a row cell; `E_MISSING` for an entry nobody claimed), `vacate` (unlinks the cells of an owner, claims kept), `owned_by(platform, owner, ctx)`, `thunk`. It knows nothing of the installer.
- `RowPool` (`relay/row_pool.rs`) is the block of cells: `take(key)` and `give_back` (`E_PLAN_FIT` when full), and the callback-order key each taken cell was inserted with. It never writes a cell.
- `SiteRows` (`relay/site_rows.rs`) is one site's list through its entry's `head`: `insert(owner, key, row, arg)` writes a cell whole, flushes it and links it by one 32-bit write at the place of its key; `remove_owner(owner)` unlinks and gives the cell back; `walk` and `len` read for tests. It is the only code that writes `head` and `next`.
- `RelayPolicy` (`dkheader`, read from the port flags once like `HookMode`): `Single`, `Chain`, `All`.
- `RelayEntry` (`relay/entry.rs`) is one entry's layout (the table above, one constants block) and its writes: `write` (thunk, descriptor, the tail built by `TailBuild` from the live site, flush; `E_FORMAT` for a recipe that reads past the site, `E_RANGE` for a tail that does not fit), `thunk`, `head`. `TailBuild` (`loader/tail_build.rs`) is a recipe's builder (and the same builder writes the plain tails of the port bss, as the recipe `[Copy { 0, len }]`). `relay.s` names the descriptor offsets (`DESC_*`), the policy code (`POLICY_ALL`), the cell offsets (`CELL_*`), the action codes (`ACTION_RETURN`, `ACTION_CONSUMED`, `ACTION_RETARGET`) and the frame offsets (`FRAME_D`, `FRAME_A0`, `FRAME_CCR`, `FRAME_TARGET`, `FRAME_BYTES`, `SITE_STACK`) with `.equ`; one host test compares them with the constants of the entry, the row pool and `dkrt_abi::site_frame`.
- `HookMode` (`install.rs`): `Plain`, or `Relay { tail, policy }` with the `TailBuild` of the site's recipe and the site's `RelayPolicy`. Produced once per port site by `port::hook_mode` (`E_FORMAT` for a relay site with no recipe); the installer never sees a flag and a zero.
- `Plan` and `Step` (`install/step.rs`): the installer plans a batch once (`Installer::plan`): per hook `Patch`, `Claim { tail, policy }` (what the claim needs) or `Join(entry)` (the site is claimed: the hook adds a row). `Plan` owns the number of hooks (`steps()` holds only those), and `Step` names the two questions the installer asks of a step: `patches_site` (a join writes no site) and `needs_stock_check` (a join's stock bytes were checked at its claim). The check, the replacing check, the layout and the install all read that plan; the install takes the pool once, only when the plan holds a `Claim` or `Join`, and nothing refuses under the mask after the plan. The installer's site table holds only plain patches that stop restores; relay sites live only in the pool.

Start (`Installer::install_gated`): layout and plan (no platform call) -> stock bytes read and checked outside the mask (`Patch` and `Claim`) -> mask, gate, live bytes compared with the saved copies (a `Claim` site against the check value of the port file; for a task site, only while every parked task waits) -> per hook, in order: `Patch` writes `jmp.l` to the entry; `Claim` is `pool.claim` (entry written and flushed), `jmp.l` to `pool.thunk`, `pool.occupy`; `Join` is `pool.occupy` alone -> flush the patched sites, the patches and the slot words -> restore the mask. The claim is made under the mask after the last refusal, so a refused install claims nothing. Stop (`Installer::restore_gated`): mask, gate, patches and plain sites restored from their saved bytes, `pool.vacate(owner)`, slot words cleared, restore the mask.

Limits: 16 sites and 32 row cells, fixed in the flash (a full pool is `E_PLAN_FIT`, decided at plan time before any write); a `Single` site takes one owner (`E_PLAN_OWNER`); CONTINUE, RETURN, CONSUMED and RETARGET. A service whose interrupt hooks are all relay hooks is not `E_BOOT_ONLY` on reload.

### 3.6 Policies per site

- single: one owner.
- chain: rows in order until one returns Consumed. Replaces bespoke walkers like key_walk.
- all: every row runs.

### 3.7 Contexts and reload

The site's context sets the row readers.

- Interrupt and above-UI readers: rows are published last and vacated first under the mask, and freed at once (grace 0).
- Task and UI readers: vacated rows retire until the existing sweep (take.rs:22-68, readers.rs:7-34).

A relayed service owns rows, not hooks, so provider_reload's interrupt check passes unchanged (provider_reload.rs:118-139).

**The call-site pattern (finding 194 "Task-context callers")**: the trig builder has task callers too (the console task, p2, and the UI and MIDI tasks). A p2 task preempted inside a relay callback by the UI task, which runs the reload, is not parked and not counted, so the relay accepts only sites whose every caller is the interrupt or masks it. The sequencer therefore relays the one call of the builder in the vector 121 handler (`cf.sequencer.hook.isr_build_trig_call`, 0x400d8200 on DT2 1.17, `consumes = true`), not the builder's entry: only the interrupt runs that call, and the other callers never reach the relay. A function with mixed callers is relayed at the call site of the context that matters. Reload while the transport plays stays refused for every service (refusal.rs:54-75).

### 3.8 Interrupt rules for row code

- No entering the owner.
- No allocation beyond firmware pools the site already uses.
- Bounded time.
- Task-level work hands plans to the row through the existing Shared<T> pattern (services/shortcuts/README.md:73-87).

### 3.9 Versioning

Every addition is additive and ships as a runtime patch bump (sdk/sdk.toml:14, 0.16.x). A minor bump would force a rebuild of every module (docs/MODULE-AUTHORING.md:1256-1260). The site flag is a new bit older code ignores.

### 3.10 Cost

One indirect call plus saving the site's live registers per relayed entry. Proven hot sites (for example Syntakt gain_index, about 93k hits at IPL 5) may keep a direct hand-written hook.

### 3.11 Memory

Roughly 100 bytes per pool entry (stub state, tail up to 80 bytes, row words) plus loader code. Measure DT2, DN2 and Syntakt free resident memory after PR #969 before merging. Finding 161 (pre-#969): DT2 51,272 B free. Syntakt container is flash-bound, 119.5 KB free with an 8 KB bootstrap margin (finding 159).

### 3.12 Full surface (decided 2026-12-07)

The prototype (section 8) builds interrupt context, one owner, and Continue, Return and Consumed. The core is flashed once, so the rest of the surface below is built before #995 merges (risk 6). Decisions by Em on 2026-12-07: rows are ordered by the service's `callback_order`; pool sizes are fixed in the flash.

**Rows.** A site's rows leave the pool entry. A second fixed block, the row pool, holds row cells of 16 bytes: `next` (the address of the next cell of the same site, 0 at the end), `row` (callback), `arg`, and the owner. The entry's descriptor word `row` becomes `head` (the first cell, 0 when nobody owns the site). The stub walks the list from `head`; with one owner the walk is one cell, the same path as today plus one load. A cell is written whole before it is linked, and is linked and unlinked by one masked 32-bit write.

**Policy.** A port `[[hook]]` with `relay = true` declares `policy = "single" | "chain" | "all"` (default `single`), packed as two site-flag bits next to bit 3. It is a fact of the site (what the firmware expects of the call), so it lives in the port, not in a service.

| Policy | Rows | Walk | Action applied |
| --- | --- | --- | --- |
| single | at most one; a second owner is `E_PLAN_OWNER`, as today | one call | the row's |
| chain | many | in order; the first row that answers other than Continue ends the walk | that row's, else Continue |
| all | many | every row | Continue (a row's other answer is ignored; rows may still edit the frame) |

**Order.** Rows of a chain or all site are kept in the service callback order (docs/ARCHITECTURE.md "Callback order"): ascending explicit `callback_order`, ties broken by the hash of the service name (`provider_rows::sort_key`), services without an order after them. The loader picks a new cell's position at insert, so a reload puts a service back where it was. There is no second ordering rule.

**Retarget.** `SiteFrame` gains a `target` word after `ccr`; a row answers Retarget (3) after writing it. The stub restores the registers and condition codes and goes on at `target` through the slot, like Consumed goes on at `resume`. The frame grows by 4 bytes, so `FRAME_BYTES` and `SITE_STACK` move; they are single-sourced (`relay.s` `.equ`, `dkrt_abi::site_frame`, the host test that compares them), and `stack_word` users are unchanged. Runtime Retarget is separate from patchkit's patch-time `retarget` mode (apply.rs), which stays as it is.

**Contexts.** The stub needs no context field: the site's readers are the port's `context`, and each context reuses the rule its plain hooks already have.

| Context | Writes | A vacated cell is reused |
| --- | --- | --- |
| interrupt, above-UI | under the mask at or above the site's level (IPL 7, as built) | at once |
| UI | as the UI task, which runs start, stop and reload, so no UI reader is inside a callback | at once; if a reload can run off the UI task, after the next UI pass (the table grace, `package/tables/ui_passes.rs`) |
| task | under the park gate of plain task hooks (install.rs: every listed task parked) | at once, after the gate |

A site read in several contexts takes the strictest rule. There is no reader counter in the stub.

A relay `task` site may be read only by tasks the park gate covers (`dkheader::PARK_TASKS`, the one list the loader's `park.rs` and patchkit both read: the BgWorker and the console task). The port hook names them in `readers` (required for a relay `task` hook, refused elsewhere), and patchkit's `check_readers` refuses any other name at generation time. MIDI-task sites (priority 7, outside the gate, finding 194 section 11) wait until the gate covers that task. Em decided this on 2026-12-07.

**Sizes.** Fixed in the flash, in `sdk/sdk.toml` limits: `relay_sites = 16` entries (128 bytes each), `relay_rows = 32` cells (16 bytes each): 2,560 bytes. Measured free memory on DT2, DN2 and Syntakt goes in the PR before merge. There is no card setting.

**Level 7.** The 6-byte site patch is not atomic, and level 7 is not maskable. A site that a level-7 handler can run is refused for runtime patching, relay or plain. DT2 and DN2 have two level-7 sources (finding 135 Q4): EPF2 (vector 0x108, FUN_40001a10, a leaf with no callees, so it reaches no site but its own code) and EDMA_INTR (ICR40). Finding 194 section 12: EDMA_INTR's slot 0x2a0 keeps the default exception handler, because its only installer has no callers [D], so no handler runs there. Syntakt's EPF2 handler is a leaf and its ICR44 slot (0x2b0) also keeps the default [D]. Open: the emulator read of those slots, Syntakt ICR44's source and the Syntakt peer CPU [O].

**Owners.**

- `RelayPool` (`relay/pool.rs`) keeps the sites: the entry claims, without an owner; owners move to the rows. Verbs as built, `occupy` and `vacate` delegating to the site's rows.
- `RowPool` (`relay/row_pool.rs`): the fixed block of cells; `take` and `give_back`. Full is `E_PLAN_FIT`, decided at plan time like a full site pool.
- `SiteRows` (`relay/site_rows.rs`): one site's ordered list through its entry's `head`; `insert(owner, order key, row, arg)` at its callback-order position, `remove_owner(owner)` (unlink, give back at once: each context's writer rule keeps every reader out of a walk while the list changes), `walk` for tests. It is the only code that writes `head` and `next`.
- `RelayPolicy` (`dkheader`): `Single`, `Chain`, `All`, read from the port flags once, like `HookMode`.
- `Action` (`dkrt_abi::site_frame`) gains `Retarget`; `SiteFrame` gains `target`.
- `relay.s`: the walk loop and the Retarget exit. It knows the cell offsets and the policy codes by `.equ`, checked by the same host test as the frame offsets.

**Proof.** Unit tests on the owners over fakes (order across reload, policy outcomes, full pools, give-back per context). Assembly tests for the stub (walk, chain stop, all, Retarget, empty list). Emulator device proof on DT2 with fixture modules only: two services on one chain site, the first stopping the chain, then a reload of the first, which keeps its place; one UI-context site that no shipped module hooks (chosen from the port data and named in the finding), loaded and reloaded while the firmware reads it. A task-context site: the BgWorker job body of `Project::updateMirror` (`cf.project.site.update_mirror.entry`, finding 194 section 11), run by a panel project save, read only by the BgWorker, which the park gate covers (device test `relay-task`: the job reaches the row of the `test/relay-task` service, across a reload of the service); the MIDI input task is outside the gate and its sites wait. The device proof is `relay-chain` and `relay-task`.

## 4. What stays separate

- Boot-time and before-card sites stay flashed. No card code exists yet.
- SHARC sites. This is a different CPU and the generated DSP core. A matching relay there would be its own one-off project.
- Data tables the firmware reads directly stay as they are.
- Existing services are not migrated. Old mechanisms move only when touched for other reasons.

## 5. Effect on existing services

| Service or module | Change |
| --- | --- |
| shortcuts | no change |
| machines | no change |
| lfo | no change |
| fx | no change |
| project | no change |
| samples | no change |
| bitmap | no change |
| rows | no change |
| core/rows platform module | no change |

Notes:

- lfo_waves is flashed only because the vector 191 tick reads it. It could move later; there is no reason to now.
- core/rows gain_index stays.
- Every device's patched image changes once (DT2 1.17, DN2 1.12, DN2 1.11 patch port, Syntakt 1.42).
- Existing services never reach relay code, so a relay fault cannot break them.
- A core change runs core/runtime:rust-tests and core/runtime:test-assembly, which every device and conformance target depends on. The merge gate therefore selects a wide device set once (docs/TESTING.md:36,51,304).

## 6. Rule change (decided)

Em decided on 2026-12-07. docs/ARCHITECTURE.md "Choosing a site: relay, hook or table" holds the rule, with interrupt context only until the relay serves task and UI contexts, and "What the core, services and modules own" holds the layer table. The digikit-service skill and docs/plans/extensibility.md carry the matching notes.

## 7. Risks

1. The 6-byte patch write is not atomic. IPL 7 masks levels 1-6, but ColdFire level 7 is non-maskable. Shared with today's installer. Check whether these devices have a level-7 source.
2. dkrt_flush (CPUSHL) instruction-cache coherence has never run on hardware (findings 07, 30, 33). Hardware check at the end of the prototype.
3. Tail recipes are decided by patchkit (3.2.1) from a closed set of PC-relative forms; any other PC-dependent displaced instruction refuses the port.
4. Interrupt time budget per relayed site.
5. Unknown other readers of a site (extensibility.md O3, O12; indirect calls in vector_191_handler).
6. The flashed surface must be complete the first time (contexts, policies, actions, frame access, pool sizing), or a second flash follows. This plan specifies the full surface; the prototype builds a slice of it.

## 8. As built (DT2 1.17, emulator; uncommitted for review)

The full surface of 3.12 is built in the one core flash: interrupt, above-UI, UI and task contexts; `single`, `chain` and `all` policies; Continue, Return, Consumed and Retarget; rows ordered by the services' callback order; pools fixed at 16 sites and 32 row cells.

Owners and layouts (3.5 has the tables): `RelayPool` (site entries of 128 bytes: thunk, `head`, `policy`, `tail`, `resume`, tail bytes), `RowPool` (cells of 16 bytes: `next`, `row`, `arg`, `owner`), `SiteRows` (the only writer of `head` and `next`), `RelayPolicy` (site flag bits 4 and 5), `Action::Retarget` with `SiteFrame.target`. The frame is 68 bytes and the site's stack starts at +72. The block is `RELAY_SITES * 128 + RELAY_ROWS * 16` = 2,560 bytes, claimed once at boot (`sdk/sdk.toml` limits). There is no card setting.

Contexts, as built. The writes follow the rule of the port's `context` for the site (`install_gated` and `restore_gated`): interrupt and above-UI sites under the IPL 7 mask; UI sites as the UI task, which runs start, stop and reload; task sites only while every parked task of the gate waits (`park.rs`: the BgWorker and the console task). A cell that is unlinked is given back at once. Order: `provider_rows::sort_key` (explicit `callback_order`, ties by the hash of the service name, services without an order last), taken from the service's record at insert, so a reload puts the cell back at its place. Refusals (`E_PLAN_FIT`, `E_PLAN_OWNER`, `E_MISSING`, `E_FORMAT`, `E_RANGE`) are made by the plan before the first write.

Level 7 (3.12): `ports/fw/rtos.toml` holds a `[[level7]]` table. `cf.rtos.level7.epf2` is closed on DT2 (the handler `cf.rtos.fn.epf2_handler`, a leaf with no callees, reaches nothing), and `cf.rtos.level7.edma_intr` is open [O] (DT2 and DN2; the handler is installed through a variable). `patchkit` refuses at generation time a service hook (`check_level7`) whose site lies in a function that a closed level-7 handler reaches; an open entry refuses nothing. Syntakt's level-7 sources are not examined [O].

Sites in use. `cf.sequencer.hook.isr_build_trig_call` (interrupt, `single`, `consumes`, finding 194 section 3) serves the sequencer service. `cf.menu.hook.panel_show.relay` (UI, `chain`, the entry of `panel_show`, finding 194 section 11) is the test site of the two fixture services `test/relay-chain-first` (callback order 100, ends the chain from its third call) and `test/relay-chain-second` (200). `cf.project.hook.update_mirror.relay` (task, `single`, readers: the BgWorker; the BgWorker job body of `Project::updateMirror`, entry `cf.project.site.update_mirror.entry`, finding 194 section 11) is the test site of the fixture service `test/relay-task`, which counts and logs each call and answers Continue; a panel project save runs the job. MIDI-input-task sites wait: that task is above the UI task and outside the park gate.

Proof. Unit tests beside the owners (`row_pool`, `site_rows`, `pool`, `entry`, `install` relay tests) and `packages/patchkit/tests/relay_stub.rs` (the stub assembled and run: walk, chain stop, all, Retarget, empty list, the instruction count). Device: `core/services/sequencer-tests` (`sequencer`, `sequencer-audio`) and `core/runtime-relay-tests` (`relay-chain`: order, chain stop and reload at the UI site; `relay-task`: the job of a panel save reaches the row at the task site, across a reload of the service). A service has no device path that stops it alone, so a vacate on the device shows only through a reload.

Cost, one owner, Consumed (the sequencer's path), counted from `relay.s`: 34 instructions of the stub (thunk 4, prologue 11, walk 4 before the row, 9 after it, exit 6) plus the row; the prototype's stub on the same path was 28. The assembled rig measures 42 for a row of 8 instructions (`relay_stub.rs`).

Then one install-and-reload on a real DT2.

## 9. Open questions

- The EDMA_INTR level-7 handler on DT2 and DN2, and Syntakt's level-7 sources (3.12 "Level 7").
- Pool size: decided, fixed (3.12 "Sizes").
- Row order: decided, the service callback order (3.12 "Order").
