# Unified site interface (site relay)

Status: proposed, 2026-12-04. Decision owner: Em. First user: services/sequencer (finding 189).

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
| 3. Platform table with a bespoke walker | key_subscribers: runtime/platform/input/module.toml:85-94, src/cf/key_subscribers.c:11,48-56; lfo_waves: runtime/platform/lfo-table/module.toml:148-157 | yes | yes, rows (tables/masked_rows.rs, platform_table/take.rs) |
| 4. Pointer-slot stub `op = "stub"` + `[[slot]]` | docs/PATCHING.md:514-526; patchkit prim.rs cf_guarded_stub | yes | yes, slot words |
| 5. Direct data or function access via ports/fw anchors and FwMem | runtime/core/abi/src/mem.rs | no | n/a |

Observation: mechanisms 1-4 are one idea (site, resident code, owner-swapped pointer) built four ways. Today's rule (docs/ARCHITECTURE.md:135) sends interrupt-level sites to a flashed table. The reasons recorded are site-specific (boot, before card, SHARC; finding 158), not inherent to interrupts.

## 3. Design

### 3.1 Pieces (the one core flash)

a. A relay pool in resident core memory, allocated from the firmware heap at boot. The entry count is the fixed `relay_sites` (16, `sdk/sdk.toml` limits); a card-configured count is open (section 9).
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

#### Prototype, as built (section 8)

Frame and callback: `extern "C" fn(frame: *mut SiteFrame, arg: u32) -> u32`. `SiteFrame` is `d[8]`, `a[7]`, then `ccr` (64 bytes; `frame.a[0]` is the site's a0; `ccr` is a u32 whose low byte is the site's condition codes, and the callback may change it for CONTINUE). Word 64 is the stub's slot. The site's stack starts at `frame + 68`: at a function-entry site `frame + 68` holds the return address and the arguments follow at `+72`. Actions (raw codes `ACTION_*` in relay.s, `dkrt_abi::site_frame::{RETURN, CONSUMED}`): 0 = CONTINUE (the displaced instructions run through the tail), 1 = RETURN (registers and condition codes restored from the frame, d0 is `frame.d[0]`, return through the return address; valid only at a function-entry site, and the site's doc says whether it is), 2 = CONSUMED (registers and condition codes restored with d0 from the frame, the frame dropped, and the firmware goes on at the entry's `resume` address as if the call that the site starts with had returned). Any other value is CONTINUE. `resume` is always a valid address: for a hook that `consumes` it is the tail offset right after the relocated call (the tail's next instruction, here the relocated `bra`), for any other relay hook the start of the tail, so Consumed on a hook that does not consume behaves as Continue with d0 changed. Chain and Retarget are not in the prototype. The site's stack starts at `frame + 68`: at a call site (no return address) the first word is the first thing the caller pushed; `SiteFrame::stack_word(n)` is raw (n = 0 is the word at the site's sp) and the service's decoder (`TrigBuild::from_frame` for the sequencer) owns the layout. The callback can run re-entrantly and follows the interrupt rules (3.8). Condition codes are saved and restored by the stub, so a relay is safe at any site.

Pool entry (128 bytes, 16-aligned (the pool start is, so a cache-line flush covers an entry exactly), `RELAY_SITES` = 16 entries in a guarded block `RuntimeMemory` claims from the firmware heap at boot, `relay_pool` cells in `runtime/core/memory.toml`):

| Offset | Content |
| --- | --- |
| +0 | `4FEF FFFC` lea -4(%sp),%sp |
| +4 | `48D7 0100` movem.l %a0,(%sp) (pushes the site's a0) |
| +8 | `41F9 <desc>` lea desc,%a0 (desc = entry + 32) |
| +14 | `4EF9 <relay_shared>` jmp relay_shared |
| +20 | `4E71` nop padding up to +32 |
| +32 | row u32: callback address, 0 = no owner |
| +36 | arg u32 (0 for now) |
| +40 | tail u32: entry + 48 |
| +44 | resume u32: entry + 48 + the resume offset of the tail |
| +48 | tail bytes: the tail built from the recipe (at most 80, `dkheader::TAIL_MAX`), padding after |

The thunk avoids MOVE: `move.l %a0,-(%sp)` sets N and Z and clears V and C before `relay_shared` can save the condition codes, so the push is `lea` plus `movem.l`, neither of which changes CCR.

The entry owns the site's tail. At first install the loader reads the live bytes of the site (just compared with the port's `check` value) and `TailBuild` writes the tail of the port file's `TAILS` recipe into the entry, before the site is patched; `desc.tail` and `desc.resume` point into the entry. Nothing of the tail is kept in the port file's bss. The patch of the site outlives the port file, and a tail built from the live site after patching would capture our own `jmp`, so the tail is never built again (reuse writes the row only). A recipe that copies past the displaced bytes is `E_FORMAT` and a tail that does not fit the entry `E_RANGE`, both before any write. The flush covers the whole entry.

The stub (`runtime/core/src/cf/relay.s`) saves d0-d7/a0-a6 and the condition codes, stores the tail in the slot, calls the row if it is set, and finishes with `rts` through the slot (CONTINUE) or through the site's return address (RETURN). The thunk is written once and flushed (`dkrt_flush`) before the site is patched; start writes the row under the interrupt mask, stop writes 0 under the mask and leaves the site patched and the entry kept, and a reload reuses the entry with a row write only.

Owners in the loader (`runtime/core/src/rs/src/package/loader/`):

- `RelayPool` (`relay/pool.rs`) owns the pool location (base, entry count, stub address) and one claim per entry, `Option<Claim { addr, len, owner: Option<u8> }>`. `locate(platform)` finds it through the info table (`E_MISSING` when absent, `E_RANGE` for an unaligned pool) and is the only constructor (a host test of another owner builds one with the `cfg(test)` `test_at`). Verbs: `find`, `overlaps`, `takes_over(addr, len, leaving)` (the one predicate: same address and length, owner none or `leaving`), `can_take` (`E_PLAN_FIT` / `E_PLAN_OWNER`, takeovers cost no entry), `claim(platform, addr, len, tail)` (writes the entry, owner none; the entry computes the tail length from `len`), `occupy` (owner and row; `E_MISSING` for an entry nobody claimed), `vacate` (rows of an owner to 0, claims kept), `owned_by`, `thunk`. It knows nothing of the installer.
- `RelayEntry` (`relay/entry.rs`) is one entry's layout (the table above, one constants block) and its writes: `write` (thunk, descriptor, the tail built by `TailBuild` from the live site, flush; `E_FORMAT` for a recipe that reads past the site, `E_RANGE` for a tail that does not fit), `fill_row`, `clear_row`, `thunk`. `TailBuild` (`loader/tail_build.rs`) is a recipe's builder (and the same builder writes the plain tails of the port bss, as the recipe `[Copy { 0, len }]`). `relay.s` names the descriptor offsets (`DESC_*`), the action codes (`ACTION_RETURN`, `ACTION_CONSUMED`) and the frame offsets (`FRAME_D`, `FRAME_A0`, `FRAME_CCR`, `FRAME_BYTES`, `SITE_STACK`) with `.equ`; one host test compares them with the entry's constants and the consts of `dkrt_abi::site_frame`.
- `HookMode` (`install.rs`): `Plain`, or `Relay { tail }` with the `TailBuild` of the site's recipe. Produced once per port site by `port::hook_mode` (`E_FORMAT` for a relay site with no recipe); the installer never sees a flag and a zero.
- `Plan` and `Step` (`install/step.rs`): the installer plans a batch once (`Installer::plan`): per hook `Patch`, `Claim { tail }` (the `TailBuild`, what the claim needs) or `Takeover(entry)`. `Plan` owns the number of hooks (`steps()` holds only those), and `Step` names the two questions the installer asks of a step: `patches_site` (a takeover writes no site) and `needs_stock_check` (a takeover's stock bytes were checked at its claim). The check, the replacing check, the layout and the install all read that plan; the install takes the pool once, only when the plan holds a `Claim` or `Takeover`, and nothing refuses under the mask after the plan. The installer's site table holds only plain patches that stop restores; relay sites live only in the pool.

Start (`Installer::install_gated`): layout and plan (no platform call) -> stock bytes read and checked outside the mask (`Patch` and `Claim`) -> mask, gate, live bytes compared with the saved copies (a `Claim` site against the check value of the port file) -> per hook, in order: `Patch` writes `jmp.l` to the entry; `Claim` is `pool.claim` (entry written and flushed), `jmp.l` to `pool.thunk`, `pool.occupy`; `Takeover` is `pool.occupy` alone -> flush the patched sites, the patches and the slot words -> restore the mask. The claim is made under the mask after the last refusal, so a refused install claims nothing. Stop (`Installer::restore_gated`): mask, gate, patches and plain sites restored from their saved bytes, `pool.vacate(owner)`, slot words cleared, restore the mask.

Limits of the prototype: CTX_IRQ sites only (another context is `E_RANGE` at load, and patchkit refuses `relay = true` with any other `context`; see 3.7 and its open item), one owner per site (`E_PLAN_OWNER`), a full pool is `E_PLAN_FIT`, CONTINUE, RETURN and CONSUMED only. A service whose interrupt hooks are all relay hooks is not `E_BOOT_ONLY` on reload.

### 3.6 Policies per site

- single: one owner.
- chain: rows in order until one returns Consumed. Replaces bespoke walkers like key_walk.
- all: every row runs.

### 3.7 Contexts and reload

The site's context sets the row readers.

- Interrupt and above-UI readers: rows are published last and vacated first under the mask, and freed at once (grace 0).
- Task and UI readers: vacated rows retire until the existing sweep (take.rs:22-68, readers.rs:7-34).

A relayed service owns rows, not hooks, so provider_reload's interrupt check passes unchanged (provider_reload.rs:118-139).

**The call-site pattern (finding 189 "Task-context callers")**: the trig builder has task callers too (the console task, p2, and the UI and MIDI tasks). A p2 task preempted inside a relay callback by the UI task, which runs the reload, is not parked and not counted, so the relay accepts only sites whose every caller is the interrupt or masks it. The sequencer therefore relays the one call of the builder in the vector 121 handler (`cf.sequencer.hook.isr_build_trig_call`, 0x400d8200 on DT2 1.17, `consumes = true`), not the builder's entry: only the interrupt runs that call, and the other callers never reach the relay. A function with mixed callers is relayed at the call site of the context that matters. Reload while the transport plays stays refused for every service (refusal.rs:54-75).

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

## 8. Prototype (DT2 1.17, emulator, uncommitted for review)

Builds: interrupt context, single policy, Continue, Return and Consumed, one site (cf.sequencer isr_build_trig_call, 0x400d8200, finding 189), pool sized from configuration.

Steps:

1. Core relay pool, stub, loader relay path (the rows are the descriptor words of the pool entries).
2. ports/fw and patchkit relay flag with the tail as data.
3. services/sequencer skeleton that fills the row and drops the trigs of the tracks its modules mute (the per-module claims are merged into one mask the interrupt reads).
4. Emulator proof: trigs dropped; reload while stopped vacates and refills with the tick interrupt firing; empty row plays stock; reload refused while playing.

Then one install-and-reload on a real DT2. Estimate: 2-3 days.

## 9. Open questions

- Is any level-7 interrupt source live on DT2, DN2 or Syntakt?
- Pool size default, and where card configuration sets it.
- Should chain and all policies order rows by service priority or install order?
