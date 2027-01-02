# Sequencer stage 2, Change: trig shaping

Status (2026-12-29): M1 and the mantra steps of section 12 are merged, Freeze included (12.10, #1360); Em's hardware check is open; the order and what waits on what are in 12.7. M2 (edits), the owner screen and user generators are later (section 9, 12.6). History: the first draft merged as #1105; Em's decisions of 2026-12-12 made `mantra` the first module (section 1.1). Builds on [sequencer](sequencer.md) (the pipeline), [site-relay](site-relay.md) and finding 196 (the step path). Marks: **[D]** read once, **[O]** open (finding 196 convention).

## 1. Goal and design

Stage 2 lets modules shape a trig that Silence let through: play it or rest it on a given pass, and later shift its note or scale its velocity or length. The service feature and SDK surface are called **trig shaping** (`dk_sequencer_shape_*`).

### 1.1 The first module: `mantra`, with pluggable generators (Em, 2026-12-12)

The first draft's `trig-shaper` (every Nth pass, probability, skip) mostly re-implemented stock trig conditions. The [stock feature inventory](sequencer-stock-features.md) (the three manuals, **[D]**) shows that stock A:B, probability, Euclid, LFOs, p-locks and song mode already cover per-step gating, and that no LFO or other modulator reaches trig-level values. The first module is therefore `mantra` (`modules/tool/digikit/mantra`): per track, a **generator** computes which steps play on each pass. The first two:

- **spiral** (golden ratio): hits spread as evenly as Euclid's, but at an irrational ratio, so the pattern never exactly repeats: each pass is a near-copy of the last with one hit displaced. Parameters: density (hits per pass on average) and offset. Stock Euclid works only with whole-number ratios within the track length.
- **gravity** (beat weight): each step has a fixed weight from its place in the bar (the downbeat strongest, then quarters, offbeats, 16ths), and a density threshold picks the steps above it. Raising density adds hits in order of musical weight, so each setting is a groove. A second parameter picks the weight map (four-on-the-floor, offbeat-led, broken). Stock probability is fixed per trig, and no knob or LFO reaches it.

Generators are pluggable: one C file each, behind one interface (section 5.1). A new generator is a file and a table entry, not a module. Generators only choose among **programmed** trigs: the user fills the track (every step, with any p-locks), and the generator rests the rest. Placing trigs on empty steps is the Create stage (section 3), not this milestone.

**Decided (Em, 2026-12-12): rules, not callbacks.** No module code ever runs in the sequencer interrupt (vector 121, INTC level 2, up to 16 builder calls per tick). The core attributes a fault, but a stray write, a hang with interrupts masked or a slow tick still takes down playback, and ColdFire has no MMU. docs/ARCHITECTURE.md "Calling module code" already says callbacks run on a task. So a module writes declarative rule words from a task; service code applies them in the interrupt. Module callbacks in the interrupt are not built.

The dynamic path stays: the module computes from task context, once per pass, through a pass clock (`dk_sequencer_on_pass`, a task callback through `ModuleCallback`, like shortcuts' `on`). The line is "data a task can write", not "code in the interrupt".

**M1 publishes step masks, not rules (Em, 2026-12-12).** A generator's output is a step mask: one bit per step of the track (128 at most). The module publishes the mask for the next pass, tagged with that pass number; at the pass wrap the interrupt switches to it and admits a trig only if its step bit is set. There is no rule decoding in the interrupt: one bit test per trig. A module that is late leaves the previous mask in force, and the service logs it. Rule words (below) move to M2, where per-trig edits need them.

M2 rule words, later: every Nth pass, pass k of N, first pass, probability, skip, relative note, velocity and length changes, a random spread, "only if the previous trig played" (one service bit per track). What they cannot: a computed function of live state, another track's note, arbitrary maths. Failure mode: a wrong rule changes what plays (indices checked, values clamped), never a crash; a late module leaves the previous rules in force.

**Rules are an overlay (decided).** They never write the pattern or the project. Unloading the module or releasing a track restores the original playback exactly.

## 2. Firmware facts (the site and the fields)

### 2.1 Where a built trig can be changed or dropped

- **The relayed call site already serves drops** (`cf.sequencer.site.isr_build_trig_call`, all three devices **[D]**): DT2 0x400d8200, DN2 0x400da098, Syntakt 0x4008cf86. Before the call the seven (Syntakt six) argument words are on the stack: track, pattern, kit, step byte, 0, out_time pointer, out_swing pointer (finding 196 s3, s13). A drop here costs no event.
- **Edits need the built event.** Two ways, both new to the port:
  1. **Call-through (preferred).** The service answers `Consumed(d0)` after calling `build_trig` itself with the frame's argument words, edits the event, and returns it. The stack is untouched, so the ISR's `lea (0x1c,SP),SP` still drops the arguments. `cf.sequencer.fn.build_trig` is declared on all three devices. **[O]** whether a service can resolve that anchor to a runtime address today, and the stack depth the nested call adds in the interrupt.
  2. **Exit site (fallback).** The join label after both builders: DT2 0x400d821e, DN2 0x400da0b8, Syntakt 0x4008cf9e **[D]**. Each displaced instruction is 6 bytes with no PC-relative form, so a `copy 0 6` tail works. It is also the MIDI builder's join (event type 3), so the hook must read event word 0 (type 1 = audio). A drop here leaks the event, so it is for edits only.
- **Syntakt's builder** (`FUN_4008b8fa`) has a different event layout: no note, velocity or length stores at event+0x26..0x28 and no note-offset constant (finding 196 s14). Gates work there; edits are **[O]**.

### 2.2 Where the fields live (DT2 1.17 and DN2 1.12, same layout **[D]**)

| Field | Step record (track base + `0x6a5*track`) | Event |
| --- | --- | --- |
| trig, mute bits | u16 per step, bit 0 trig, bit 2 mute-like | none |
| condition, second condition, probability | bytes at +0x280+s, +0x300+s, +0x380+s (-1 = none); track default +0x490 | decided inside the builder by `FUN_401385e4` (DT2), 0 = drop |
| note, velocity, length | track defaults +0x485, +0x480, +0x481; per-trig note records of 6 bytes at pattern+0x6a50+6*idx, idx a s16 at pattern+(track*0x80+s+0x9528)*2 | event+0x26, +0x27, +0x28; **filled only when idx < 0**, else the event carries idx at +0x20 and the record base at +0x1c |
| micro-timing | record byte +5 | out_time pointer (argument word 5) |

Consequence **[D]**: a panel-placed trig has a note record (DN2 measurement, finding 196 s14), so writing event+0x26.. alone is not enough. An edit must set event+0x20 to -1 and write all three bytes from the record. **[O]** whether the event's consumers honour idx = -1 with filled bytes, and the record's velocity and length bytes (255 may mean "track default"). This is the main firmware risk for edits, and why a consumer check sits before M2 (section 9).

### 2.3 Pass counting

The stock condition code evaluates "every Nth pass" as `pass % N == k` over a per-track u32 counter that `pass_wrap` bumps (DT2 0x44e6669c, the first read in `FUN_401385e4` **[D]**; DN2 0x4463fcbc, Syntakt 0x444db318, the same first read **[D]**). The service reads the counter and needs no module code. Declare `cf.sequencer.value.pass_counter` for DN2 and Syntakt (today DT2 only). **[O]** the counter's value for a step on the pass boundary, settled by the device test. The service must not call the stock evaluator: it writes per-track "last result" state (DT2 0x44e66669) that the user's own conditions read. A trig dropped before the builder never updates that state, as a Silence drop already does **[O]** whether that matters for neighbour-style conditions.

Stock offers A:B conditions and a step probability (the A:B maximum is not printed in the manuals; the firmware reading says 8). Per-step gating alone is therefore not a reason for a module; the step masks of M1 exist for generators, whose patterns stock cannot produce (section 1.1).

## 3. Feature placement

| Feature | Stage | Site | Devices |
| --- | --- | --- | --- |
| step mask per pass (rhythm generators, M1) | Change gate | call site | all three |
| every Nth pass, pass k of N, probability (rule words, later) | Change gate | call site | all three |
| note shift, velocity and length change, spread | Change edit | call-through or exit | DT2, DN2; Syntakt **[O]** |
| nudge (timing) | Change edit | out_time pointer, argument word 5 | **[O]**, later |
| ratchet, retrig, roll | Repeat | schedule site, DT2 0x400d82fe | DT2 only declared; clone proven in the emulator **[D]**. Each stage needs one declared capability in `[capabilities]`, since the anchors are DT2-only **[O]**; converts with the facet work ([extensible architecture](extensible-architecture.md), PR 3h) |
| generate a trig on an empty step | Create | event alloc and schedule | later; also needs a declared capability **[O]**, same as Repeat |

A gate runs at the call site before any event exists, so it shares `Verdict::Skip` with Silence. Silence stays first and wins: a silenced track never reaches a rule.

## 4. Combining modules: per-track ownership (decided)

No composition. A track's shaping belongs to one module at a time. A module claims tracks; a second claim on a claimed track is refused with `E_DECL_FULL`-style clarity: a distinct error code (`E_CLAIMED`, in the surface) and a log record naming the current owner. Reasons: most users run one sequencer module at a time; generative modules (Create) fit the same model; the service stays reusable for several future modules.

- **One owner of track ownership.** `TrackOwners` (service crate, one file) is the single table of "which module owns track t" for both Change and Create. Create's generator track claims (sequencer.md section 6) and shaping claims go through the same `claim`, so a track owned by a generator cannot also be shaped by another module. A module that is both (a generator that shapes its own trigs) claims once. This replaces the per-stage claim checks in sequencer.md; the `tracks` resource count stays as written there.
- **Silence is unchanged:** any module may mute, a union of masks, independent of ownership.
- The earlier rule "gates AND, edits add" is removed. Composition on one track can be added later if a real case needs two modules on one track.
- The service exposes the owner of a track (`TrackOwners::owner(track)`, a read-only export) for the screen in section 8.

## 5. Owners

Service crate `services/sequencer`, new files:

| Owner | What it is | State (private) | Verbs |
| --- | --- | --- | --- |
| `TrackOwners` | which module owns which track, shared by Change and Create; task side | one owner slot per track | `claim(consumer, tracks)`, `release(consumer)`, `owner(track)` |
| `StepMasks` (M1) | the published step masks, a `Shared` static the interrupt reads | per track: the mask in force and the next mask, each tagged with its pass number (16 bytes plus 4 each; about 640 bytes for 16 tracks) | `publish(consumer, track, pass, mask)` (owner only, task side), `admits(track, step, pass)` (interrupt, one masked read), `clear(track)` |
| `PassClock` (M1) | tells modules that a track wrapped, on the task side | the last pass seen per track | `poll(core)` from the service task: for each track whose pass counter moved, call the owner's `on_pass` |
| `ShapeBanks` (M2) | the shape rules per holder; task side | per holder (8, as `HOLDERS`): two banks of rule words per owned track | `open(consumer)`, `write(consumer, track, step, rule)`, `publish(consumer)`, `clear(consumer, track)` |
| `ShapeRule` (M2) | one rule word (8 bytes): decoded fields, no state | period, phase, probability, skip, note delta, velocity delta, length delta, spread | `decode(word)`, `gate(pass, prng) -> bool`, `edit(&mut Edit)` |
| `ShapeTable` (M2) | the published pointers the interrupt reads, a `Shared` static like `DKRT_SEQ_SILENCE` | one pointer per track (one owner per track) | `publish` (owner only), `lookup(track, step)` |
| `Change` (exists, empty) | stage 2 run by `TrigPipeline` over the statics | none | `admit(core, &TrigBuild) -> Verdict` (M1: `StepMasks::admits`), `edit(core, &TrigBuild, event)` (M2) |
| `ShapeRandom` (M2) | the stage's own generator, never the firmware's PRNG state | one u32, seeded at start | `next(core)` |

Interrupt code never enters `ShapeBanks` or `TrackOwners`; it reads `ShapeTable` inside one masked section, as `Silence::admits` does. Because a track has one owner, the table is one pointer per track, not per holder. Absolute "set" edits are allowed within one owner (order no longer matters across modules).

### 5.1 The `mantra` module (policy and UI only)

| Owner | File | What it is | Verbs |
| --- | --- | --- | --- |
| `Generator` | `generator.h` | the interface: id, name, parameter list, and `mask(params, pass, length, out)`; pure, no state, no device calls | - |
| `Generators` | `generators.c` | the table of generators; the settings' generator choice is built from the same list | `find(id)`, `count()` |
| spiral | `spiral.c` | the golden-ratio generator | `spiral_mask` |
| gravity | `gravity.c` | the beat-weight generator and its weight maps | `gravity_mask` |
| `Mantra` | `mantra.c` | which tracks the module drives and their settings; claims tracks, publishes the next mask on each pass | `drive(track)`, `release(track)`, `on_pass(track, pass)` |
| `MantraPage` | `mantra_page.c` | the device page (section 8.1) | `draw`, `on_key` |

The module calls `dk_sequencer_shape_claim` once per driven track and, in `on_pass`, computes the mask for pass + 1 and calls `dk_sequencer_shape_mask`. Generators live in the module until a second module needs them; then they move to an SDK library unchanged.

## 6. Resources and conflicts

- **Shape banks.** A bank is 128 steps x 8 bytes = 1 KB per owned track, double-buffered (write the inactive bank on a task, then swap the pointer in one masked write). All 16 tracks is 32 KB with the double buffer, one owner per track, so no per-holder multiplication. **[O: the service's memory budget]**. The service declares a counted resource `shape_tracks` in `module.toml` `[[service.resource]]`, N sized from the budget (start with 16). Packing it is RC3 work; until then `claim` refuses past N with `E_DECL_FULL`.
- **Event pool.** Change allocates nothing: gates drop before the builder, edits change the event in place.
- **Tick budget.** No per-module code, so no `tick_budget`. The service's cost is declared once: one table lookup per trig, O(1), about 60 instructions. The bound is a gate, not a test.
- **Two modules on one track.** Refused at claim (section 4).
- **Reload.** As Silence: a module detaching releases its tracks and banks; no state carries over a service reload; the module re-claims in `init`.

## 7. SDK surface

M1:

```c
int dk_sequencer_shape_claim(dk_sequencer_t *seq, uint16_t tracks);
int dk_sequencer_shape_mask(dk_sequencer_t *seq, uint8_t track, uint32_t pass, const uint8_t mask[16]);
int dk_sequencer_shape_release(dk_sequencer_t *seq, uint8_t track);
int dk_sequencer_on_pass(dk_sequencer_t *seq, dk_sequencer_pass_fn fn, void *ctx);
int dk_sequencer_track_owner(dk_sequencer_t *seq, uint8_t track, uint32_t *owner);
```

M2 adds the rule calls:

Handle based, as `dk_sequencer_open` and `dk_sequencer_skip_tracks`; no C macros, plain functions, per-surface versioning (`services/sequencer/dks/surface.toml`):

```c
int dk_sequencer_shape_write(dk_sequencer_t *seq, uint8_t track, uint8_t step, const dk_shape_rule_t *rule);
int dk_sequencer_shape_clear(dk_sequencer_t *seq, uint8_t track);
int dk_sequencer_shape_publish(dk_sequencer_t *seq);
```

`dk_shape_rule_t` is a plain struct with fixed-width fields and a `size` field first. Errors as the skip call: `E_CONTEXT`, `E_RANGE`, `E_DECL_FULL`, `E_BUSY`, plus `E_CLAIMED` for a track another module owns (the log record names that module). Additive, so a runtime patch bump (site-relay 3.9).

## 8. Display and workbench

### 8.1 On the device

The firmware draws the trigs that are programmed, so on the stock sequencer page a filled track shows all its trig keys lit while the generator plays only some. The playhead moves as usual. The module therefore has its **own page**, as track-solo has its controls: for each driven track, the current pass's mask as a step row, the generator and its parameters, and density on a knob. A shortcut opens it, through the shortcuts service. Drawing on the trig LEDs means hooking the firmware's LED refresh: later, unscoped. The trig LEDs are not tied to playback on DT2 1.17 **[D]** (decompile read, 2026-12-12): the grid refresh (`PatternGridView::vfunc_18`, 0x4006fc6e) lights the programmed trig bits (via 0x400542ca) and the playhead step (0x400f5600) and reads no played-this-tick state, so a rested step looks like any other trig. Showing rested steps would mean hooking the per-key setter call near the end of that loop (about 0x40070384, exact site **[O]**) to pass another colour for steps the mask rests: roughly 30 to 60 bytes of ColdFire plus a mask read. DN2 and Syntakt are **[O]**.

### 8.2 In the workbench

Through the module UI path ([workbench module UI](workbench-module-ui.md)):

- **Typed settings** in `workbench.toml`: per track, the generator (a choice built from the generator table), density, offset and weight map, plus the driven tracks. Patchkit generates the C getters and the TypeScript schema; the workbench shows the generic form at once. The device page and the workbench edit the same settings (one source of truth), and the project saves them with the module's settings, so a project recalls its mantra settings.
- **A query** in `workbench/mantra.proto`: `Patterns` returns each driven track's mask for the current pass and the pass number. A Solid page (`workbench/Panel.tsx`, as project-manager has) draws a live step grid.
- The page asks the device for masks; it never runs the generators in TypeScript (one implementation). Its preview and tests use the memory channel, as project-manager's do.

## 9. Milestones and build order

Order decided by Em (M1 revised 2026-12-12):

| Step | Content | Payoff | Confidence | Size |
| --- | --- | --- | --- | --- |
| **M1: rhythm generators** (about 2 to 3 days of agent work plus one batched device run) | | | | |
| 1 | Port rows: `pass_counter` on DN2 and Syntakt, a `step` accessor on `TrigBuild`; static check whether played trigs light their key | enables masks everywhere | high | part of a day |
| 2 | Service: `TrackOwners`, `StepMasks`, `PassClock`, `Change::admit`; SDK calls, `surface.toml`, generated exports; unit tests | modules can publish masks | high | 1 day |
| 3 | `mantra` module: generator table, spiral, gravity, `Mantra`, device page, `workbench.toml` settings (generic form in the workbench); host C tests of the generators | first shippable feature | high | 1 day |
| 4 | Device test on DT2 and DN2 in one batched run; Syntakt by hardware check | proof | high on DT2/DN2, medium on Syntakt | one gate run |
| **Follow-up** | | | | |
| 5 | Workbench grid page: `mantra.proto` `Patterns` query and `Panel.tsx` | live view in the workbench | high | about a day |
| **Check** | | | | |
| 6 | Firmware check of the consumers of the built event: static read, plus one emulator check on DT2 (idx = -1 with filled bytes) | settles the note-record risk (2.2) | medium | 1 day |
| **M2: edits** | | | | |
| 7 | Call-through spike (resolve `build_trig`, edit the event; exit site as fallback) in the assembly tier, then `Change::edit` (note, velocity, length) and device test on DT2 and DN2 | edits | medium after step 6 | 3 days |
| 8 | Syntakt edits, after its event layout is established | parity | low (**[O]** layout) | 1 to 2 days, may stay gate-only |
| **Later** | | | | |
| 9 | **Bake**: write the resolved result into the recorded trigs and release the rule. Fixed offsets bake exactly; per-pass gates (probability, every Nth) either freeze one outcome or map onto the firmware's own trig conditions where an equivalent exists, checked per device. Needs a pattern-write path, probably through the project service, so it is its own milestone | keep a shaped result | low until the write path is read | own milestone |
| 10 | **Owner screen**: a sequencer screen to choose, per track, which module owns it (none, mantra, a later module), over `TrackOwners::owner` | user control of combination | medium | follow-up |

**Status (2026-12-20):** steps 1 to 5 are done (M1 and the workbench page; see 12.7). Step 9 became mantra's Freeze (12.10): built, service and mantra (`dk_sequencer_freeze_rests`, sequencer 0.16.5). Steps 6, 7, 8 and 10 are not started and wait for a module that needs them.

**Status (2026-12-30):** mantra's device page and Tracks tab show three states for a step: plays, rests (a trig that is not picked) and no trig. The sound does not change.

M1 is small: about 200 lines of service code, about 300 lines of module C and generated SDK calls; the device run is the long pole. M2 waits for a module that needs edits. M1 has high confidence on DT2 and DN2. **Confidence for the edit site is low-to-medium** until step 6: the call site and the exit join are verified by reading, but the idx rule and the Syntakt layout are open.

## 10. Tests (pyramid)

- **Unit, M1** (`FakeCore` and host C, no firmware):
  - `StepMasks`: a mask published for pass p+1 takes effect at the wrap, not before; a late publish leaves the previous mask; a step bit decides admit; release clears it.
  - `PassClock`: one `on_pass` per wrap and track.
  - Generators:
    - spiral: hits over many passes equal density × passes ± 1, and no pass sequence repeats within 64 passes;
    - gravity: raising density only adds steps (each mask contains the previous one), and the order follows the chosen map.
- **Unit, M2** (`FakeCore`, no firmware): `ShapeRule::gate` over pass counters (period 1..16, every phase, first pass); probability with a seeded `ShapeRandom` (rate over many draws, extremes 0 and 100); `Change::admit` and `edit` over a fake frame (silenced track wins; deltas clamp; step 128 and track 16 refused); `TrackOwners` (second claim refused and names the owner, release on detach, shared with a generator claim); `ShapeBanks` (claim refusal at the limit, publish swaps whole banks).
- **Assembly or integration** (real service `.dks`, no firmware): the relay row with the new hook loads, a claim and publish reach the `ShapeTable` static, a detach clears it. The call-through spike lives here (M2).
- **Device, SHARC devices (DT2, DN2), M1**: a `mantra` test beside `sequencer-audio`. A track with a trig on every step, driven by gravity at density 4, sounds only on the four quarter steps (onsets per step window in the PCM); unloading the module restores all 16. Spiral is proven in the unit tier; the device test proves only that a published mask decides what sounds. M2 adds a note shift of +7 moving the tone to the expected bin. Waits are on emulated time and the pass counter, never wall time. The asserts name the reason: the firmware's pass counter and builder decide what a pass is.
- **Syntakt** (no SHARC audio): the relay test runs there (a rested step is seen as the builder not called, through a service-owned counter word readable by symbol); sound is a hardware check at the end of M1, added to docs/HARDWARE-CHECKS.md.
- **Workbench page** (follow-up): a page test over the memory channel, as project-manager's.
- Not tested: rule-word layout against itself, the surface text, the tail recipe bytes (a gate command).

## 11. Decisions for Em

Decided 2026-12-12:

1. **Rules, not callbacks** (option A). Module callbacks in the interrupt are not built; the dynamic path is rules rewritten from a task.
2. **Name:** trig shaping, `dk_sequencer_shape_*`. (The module name `trig-shaper` is replaced by decision 6.)
3. **Order:** M1 gates, then the consumer check, then M2 edits, Syntakt edits last. (Also decided; kept here for the record.)
4. **Combination:** per-track ownership, no composition; Silence stays a union.
5. **Overlay only:** rules never write the pattern; unloading restores playback exactly.
6. **First module: `mantra`, with pluggable generators** (spiral, golden ratio, and gravity, beat weight, first; names chosen by Em), not a re-implementation of stock conditions (section 1.1).
7. **M1 publishes step masks per pass from a task;** rule words wait for M2.
8. **Display:** the module's own page on the device, LEDs later; in the workbench, typed settings (generic form) first, then a grid page over a `mantra.proto` query.

Open (**[O]**):

- The LED colour hook for rested steps: its exact site on DT2, and the refresh path on DN2 and Syntakt (section 8.1).
- The service's memory budget for M2's shape banks (sets `shape_tracks`); M1's masks need about 640 bytes.
- Syntakt's event layout, and so whether Syntakt edits are possible.
- Nudge (micro-timing) through the out_time pointer: whether it is in scope, and its site.
- Whether skipped trigs may leave the user's neighbour-style condition state un-updated.
- **A track-length export is deferred to 12.1** (a `dk_sequencer_track_length` read for mantra instead of its `steps` setting). Finding 196 records a track length u16 at track base +0x48c, and DT2 1.17 and DN2 1.12 read it at matching sites (the per-tick handler and transport start), but it is the length only when the pattern mode byte (pattern +0x1db79) is non-zero; in mode 0 the length is the pattern's u16 at pattern +0x1db74, and a non-zero byte at track +0x5a4 (a step list of up to 128 s16 at +0x5a5, the bake path of finding 196) overrides both for the wrap. The effective length is therefore three fields and two modes, so it needs four port values (the three offsets and the mode) and a decision on the step list, not one value row. Syntakt's record is 0x499 bytes and the field is not located there **[O]**. Until then mantra keeps the `steps` setting.
- Whether `TrackOwners` moves into the core's resource ledger once RC3 packs resources, or stays a service check.

## 12. Mantra after M1 (proposal, 2026-12-13; for Em)

M1 is proven on DT2 and DN2 (#1122). Em reviewed the follow-ups on 2026-12-13; this section orders them. Sizes are agent time.

### 12.1 Track length from the firmware (first)

- **Why:** the `steps` setting must match the track's real length by hand. When it does not, steps past it always play and nothing warns.
- **What:** a sequencer service call `dk_sequencer_track_length(seq, track, *len)`, read in task context, owned by one service owner (`TrackLength`) that applies the firmware's rule: the track's u16 at +0x48c when the pattern mode byte (pattern +0x1db79) is non-zero, else the pattern's u16 at +0x1db74, with the step list at track +0x5a4 overriding both for the wrap. Four port values (the three offsets and the mode). Mantra reads it each pass and the `steps` setting goes away.
- **Devices:** DT2 1.17 and DN2 1.12 read the same fields **[D]**. Syntakt 1.42 is located (finding 196 section 15) and the service reads it (2026-12-16); its device test counts the step counter against the answer. One rule on all three devices: the previous pattern while the track's flag byte is positive, else the live one (finding 196 section 15). Mantra's 16-step fallback is reached only when the call answers `E_NOT_FOUND` (a host build, or a port without the values) or `E_BUSY` (no live pattern yet); on the three devices the call answers before the first play.
- **Capability, not error:** the Syntakt track length must become a declared device capability in `[capabilities]` (`devices/*.toml`), so code branches on the capability, not on `E_NOT_FOUND`. `E_NOT_FOUND` stays only as a guard, and mantra's fallback of 16 comes from device data **[O]**. This converts with the facet work of the Syntakt/machines session ([extensible architecture](extensible-architecture.md), PR 3h).
- **Tests:** unit over `FakeCore` for the rule (both modes, the step-list override); the mantra device test drops its `steps` setting.
- **Size:** about a day; medium confidence (Syntakt open).
- **Correction (2026-12-16):** the builder's step runs to the track length while the list is the pass, so the mask is indexed by `step % list count`, as the firmware's builder does; the service keeps the count beside each published mask (finding 196 section 5).

### 12.2 Generated descriptor header for host tests (done, 2026-12-16)

`workbench_descriptor.h` was the last generated file hand-copied into mantra's host tests. Patchkit now also writes it, and the generators' C (12.9), as tracked files in the module's `workbench/gen/`, the way it already writes `settings.ts`: `patchkit workbench-ts MODDIR --write`, with `--check` as the module's `workbench-ts-check` target (so a stale file fails the merge gate). That is the choice the repo already makes for `module_ids.h` (a tracked file, a freshness check, host tests that need no build); the build itself still generates the same text into its temporary folder, so a stale tracked file cannot change a build. The host lifecycle test includes the real header over a fake byte store behind `dk_settings_get` and `dk_settings_put`; `tests/host/workbench_descriptor.h` is gone. The two other modules with a `workbench.toml` (bootscreen, settings-a) get the tracked header too; nothing reads it there.

### 12.3 Every voice track, each off by default

- **Why:** mantra drives at most three tracks today, because each driven track takes four typed settings and a module's settings descriptor is capped at 512 bytes. The service and the generators already work on any voice track.
- **What:** mantra keeps its per-track configuration (on or off, generator, density, offset or map) as its own record, saved with the project, instead of typed settings. Every voice track of the device profile is listed, each **off by default**, so mantra never touches a track until the user turns it on. The device page and the workbench editor (12.4) edit the record through mantra's `mantra.proto`. No runtime change.
- **Alternative not chosen:** a per-track table kind in the runtime's typed settings: useful to other modules too, but a runtime change; revisit if a second module needs it.
- **Tests:** host C tests of the record (defaults, round trip, the claims it implies); the device test turns on one track.
- **Size:** 1 to 2 days; high confidence.

### 12.4 Workbench editor: per-track settings, the generator list and a preview

- **Not a live step view:** what is playing is better heard; the stock grid and the device page already show the pass.
- **Per-track editor:** each voice track with on or off, its generator and that generator's parameters, with the generator's description.
- **Generator list:** each generator's name, description and parameters, from the generator table (one source: the device answers a `Generators` query).
- **Preview:** the pattern a track's settings produce over the next 8 to 16 passes, drawn as a grid, so density and offset can be judged before listening. Since 12.9 it runs the real generators compiled to wasm in the workbench, with no device query.
- **Size:** about 2 days; high confidence.

### 12.5 The effective pattern on the trig LEDs (widened by Em, 2026-12-14)

Like stock Euclid mode, the trig keys show the pattern a track will actually play. While a generator's parameters are being edited, the LEDs update as an encoder turns; steps the mask rests show dim or off. The playhead keeps advancing over them as it does today (Em, 2026-12-14): the firmware lights the playhead step separately from the trig bits (0x400f5600 and `FUN_4003094a`, section 8.1), so the hook changes only the colour of rested trig steps and never the playhead.
- A rested step is a step with a programmed trig that mantra does not play on this pass. Today the LEDs show programmed trigs only, so a rested step lights like a playing one.
- **Route (built, 2026-12-17):** a relay hook of the sequencer service at the shared 6-byte LED write of the grid's step loop (`cf.sequencer.hook.grid_trig_led`, context UI, sites in [finding 205](../findings/205-trig-leds-and-trig-writes.md), **[V]** on the emulator). `TrigLed` (`services/sequencer/src/leds/trig_led.rs`) recolours a plain trig (layer 2, the device's plain value) of a step that `StepMasks::rests` names for the pass the track's counter shows; the look is `TrigLook::rested`, one value a device (provisional: DT2 and DN2 0x1a, Syntakt 4; Em chooses). It works for every module that publishes masks; no module change.
- **What shows:** only in grid recording (the step loop is drawn in no other mode). A rested step shows the look from the pass whose mask is in force; a mask waiting for exactly that pass is read as it is, before the pass's first trig puts it in force. Pass 0, the first pass of every start (the firmware zeroes the pass counter at PLAY and CONTINUE, [finding 196](../findings/196-dt2-sequencer-step-path.md) section 16), has its own mask: a module publishes it with `dk_sequencer_shape_mask` and pass 0, the service keeps it until replaced or released and plays it at every start, and a stopped transport shows it on the keys (so they show the pattern before the first play); a paused or playing one shows the pass the counter stands at. The firmware's other light, layer 3, marks a step that has a lock of any parameter (the test reads a count of locked parameters for the track and step, with no selected parameter; finding 205 section 5b, a correction of an earlier reading): a trig with a lock and a lock without a trig write the same layer 3 value, so for a rested step in layer 3 the service reads the step's trig bit (bit 0 of the flag word at the start of the track's record, from the record `pattern_in_use` chooses) and recolours only a real trig, keeping layer 3, so whatever the stock does for a locked step stays; a lock without a trig is left alone; muted, edited, Euclid, off and playhead writes are untouched. While a queued pattern switch is still playing the previous pattern the trig bit is that pattern's, and the grid draws the live one: for those few steps a key can take its colour from the playing pattern. Cost: one comparison for every write that is not a plain trig, one masked section for a plain trig (at most 480 calls a second), and the transport predicate for a rested-candidate trig.
- **[O]** whether a module view may drive the trig LEDs directly while it is open (an LED API in core/ui), which would avoid the hook while the page is shown. A static read decides which, first.
- About 2 to 3 days; medium confidence.

### 12.6 Later: generators made and uploaded by the user

(History: the first idea, before the decision below.) Generators become their own small loadable units in the 12.9 layout (a generator module kind), found by their standard entry, instead of entries compiled into mantra's table. The workbench could then build a generator from a template and upload it, and the editor (12.4) lists it like the built-in ones. Its own milestone, with its own plan.

**Direction (Em, 2026-12-16): users write generators as text, not C.** Superseded by [generator language](generator-language.md), decided 2026-12-23: our own small language compiled in the workbench to our own bytecode, run by a small interpreter on the device. The nanoexpr formula direction below is no longer the plan and is kept as history. The built-in C generators become scripts once scripts are fast enough (Em, 2026-12-29).

- **A formula per step**, in the same `generator.toml`, instead of `generate.c`: `play = "(step * density) % length < density"`, over `step`, `pass`, `length`, `track` and the declared parameters. A `score` form, where the highest `density` steps play, covers weight maps such as gravity. No loops, so a formula cannot hang the device; nothing is compiled by the user; it can be sent while mantra plays; and the workbench can preview it with the same evaluator and no device.
- **Evaluator:** [nanoexpr](https://docs.rs/nanoexpr) 0.2.1 (Rust, `no_std`, no allocation, integers, comparisons and `?:`, compiles into a caller's buffer, MIT). Read, not tried: first release 2026-10, one author, not tested on the ColdFire. Pin the version.
- **Trial first** (about an hour): build it for the device; measure its size and the time of 128 steps in the UI task.
- **Idea, not decided:** a second text form after live-coding tools, the rhythm notation of TidalCycles and Strudel (`x(3,8)`, one variation per pass). One of their cycles is one of mantra's passes. It would be our own small parser for part of the notation, because their code is under a GPL-type licence (to be checked).

### 12.8 Hardware feedback and the redesign of 12.3 and 12.4 (Em, 2026-12-14)

Em's first hardware test on DN2 found:
- the device page is not an editor. TRK + PAGE showed "no lane drives a track", with nothing to do there;
- the workbench form edits three "lanes" (track, generator, density, offset or map). The lanes are an artefact of the 512-byte typed-settings descriptor, not a musical concept, and the form's layout and wording are confusing;
- Save from the workbench fails with `E_MODULE_UI_SCOPE` while project settings are active;
- a stuck key: the page took the hold key's release (handled separately, docs/plans/shortcuts.md "Key capture and release").

12.3 and 12.4 merge into one step:

- **The device page is the editor.** TRK + PAGE opens mantra for the currently selected track. The target is the existing page pattern (parameters on the encoders, with the encoder glyphs, as the machine and FX pages do). It has:
  - on/off;
  - generator (a choice: spiral, gravity), with its one-line description;
  - the generator's own parameters, as it declares them (12.9): for spiral, density and offset; for gravity, density and map (four-on-the-floor, offbeat-led, broken).
  
  This pass's steps are drawn below. TRK + trig changes the track being edited, as everywhere on the device. With no track on, the page still shows the selected track, off, ready to turn on.
- **On/off first (Em, 2026-12-14; changed 2026-12-18):** the first cell of the device page is ON, drawn with the design system's switch glyph (`widget/switch`); turning it right switches on, left switches off. Em dropped the separate trigger action "toggle this track's generator" (docs/plans/shortcuts.md 8.8b): there is one way to switch a track on or off, the cell (and the Workbench page).
- **How it is built (Em, 2026-12-16):** straight as a knob page, with no menu version first. The earlier plan started with a core/ui menu because encoder turns did not reach tool views; they do now (`dk_ui_view_set_input`, #1202). The page uses the design system's own components (parameter row, knob cells, choice, toggle) and the key and turn rules of docs/design/design-system.md section 15. It shows one track:
  - the title with the track and on/off;
  - the generator and its parameters on the encoders, built from the generator's declaration (12.9);
  - the pass that plays now as a step row, 16 steps at a time for a longer track, and the pass number.

  It edits the same per-track settings as the workbench page (12.8a), so each shows the other's changes. It waits for step 3 of docs/plans/shortcuts.md 8.13 (pages and their keys) and the component batch (#1260).
- **Per-track configuration** in mantra's own settings keys (one entry per voice track, from the device profile's track count), written with `dk_settings_*`. Scope is the runtime's concern: device scope without the project service, the project overlay with it. Mantra never sees the scope. No lanes, no typed-settings limit; `workbench.toml` keeps no per-track fields.
- **The workbench mantra page** has one row per voice track (on/off, generator with description, the generator's own parameters) and a preview of the next 8 to 16 passes (12.9). Edits go to mantra through `mantra.proto` (Get, Set), and mantra writes them with `dk_settings_*`, as the device page does, so they work under the project overlay today.
- **Size:** about 3 to 4 days.

#### 12.8a The workbench page first (design agreed with Em, 2026-12-16)

The per-track settings and the workbench page do not need the key steps, so they come before the device page. This replaces what 12.8 and 12.9 say about the preview and about where the generator list comes from.

- **Page:** all voice tracks on the left (on or off, the generator, what plays now); the selected track on the right (on/off, generator, that generator's parameters, the next passes). The controls are built from the generator's declaration.
- **Look (Em, 2026-12-16):** SolidJS, the app's own theme and style as far as possible. The page is built from the shared components (`@digi/module-ui/ui`: Switch, Select, SettingRow, StatusChip, ErrorLine) and the host's palette tokens, laid out like project-manager's page (list left, details right), with no colours or fonts of its own. A control that is missing there is added to the shared kit, not to mantra.
- **The generator list comes from the device** (`dk_generators`), not from the page's bundle: a mantra built with one more folder shows it without a page change.
- **The preview comes from the device too.** The page exists only for a loaded module, so mantra computes the next passes with the code that plays. No second build of the generators for the browser. A preview without a device comes with user generators (12.6).
- **Stored per track:** on or off, the chosen generator, and each generator's own values, so switching a generator and back keeps them. Generators and parameters are identified by name, never by position. A stored generator that the module no longer has leaves the track as programmed and is kept. The three lanes and their settings go; saved lanes are not converted.
- **Polling:** a module cannot push, so the open page asks for a small state (the revision of the settings, and each driven track's pass) a few times a second, and reads the rest only when it changed.
- **A module's queries may change state** (docs/plans/workbench-module-ui.md "Queries" had them read-only). A lost reply can make the page send a request twice, so a method that changes something must be safe to repeat: it carries the whole new value, and it says so in the schema with protobuf's own `option idempotency_level = IDEMPOTENT`. Two writers (the page and the device) are kept apart by the revision the request names.

**Built (2026-12-16).** The module's README describes the page and the stored value; the messages are in `workbench/mantra.proto`. What a later step needs to know:

- **Stored value** (`track_settings.c`, codec `track_value.c`): one key per track, `t0` to `t15`, at most 128 bytes: a version, on or off, the chosen generator and a group of values per generator, all by the hash of the name. Every value the user wrote is stored, equal to the default or not, so a saved project does not follow a changed default. When it is full, the groups of the generators chosen longest ago go first. Worst case 2384 of the record's 8192 bytes; with spiral and gravity 960.
- **No cache:** each UI pass reads every track from `dk_settings_get`, so a project switch needs no rule. Each track has a revision and all tracks together have one, both hashes of the stored bytes.
- **Writes:** `SetTrack` names the revision of its track. An equal write answers success whatever the revision; a stale one writes nothing and answers with the device's settings.
- **An edit is heard in the next pass:** the mask of pass N + 1 goes out when pass N is heard, and again when the settings change after that. An edit that lands between the start of a pass and the moment mantra hears of it is heard one pass later. The first pass of every start is shaped by the mask published for pass 0, when the track is claimed and when the settings or the length change; a track claimed while the transport plays is shaped from the next pass.
- **Limits of a declaration** (names, labels, choices, parameters) have one owner, patchkit's `generators/limits.rs`; a message too small for them fails mantra's build.
- **One track's state** is `mantra_track.c`; `mantra.c` joins the tracks to the services and the settings.
- **Size:** the `.dkm` is 17.5 KB (6.8 KB before): the messages about 5 KB of code, the stored values about 2.5 KB.
- **Not proven:** the page against a device, and real hardware.

**The device knob page, built (2026-12-18), as Em chose it (mock-up `mock-aligned`, then the ON cell).** It replaces the list page, as designed under "How it is built" above. 128 x 64: the title strip ("T3 GRAVITY": the track and the generator, TAKEN after it when another module owns the track, "T3 NO GENERATOR" when the build lacks it; ON and OFF are in the cell, not the title); four knob cells at the stock parameter page's first row (knob boxes at x 24 + 26c, top row y 13; the space left of them is empty): A ON (the switch glyph; right switches on, left off, more turning does nothing; it works also when the generator is missing), B the generator, C and D its first two parameters; the third and fourth parameter are on a second page (A and B there, nothing repeated, C and D empty), with the page dots at the right edge, and LEFT and RIGHT move between the pages (not used, so they go to the firmware, when there is no second page); and one row of 16 steps under the knobs, in four groups of four, each under its knob (boxes 5 x 8, gap 1, group g at x 22 + 26g, top y 46): the page the firmware's trig keys show, steps past the track's length not drawn, played = filled, rested = outline, the playhead a bar under its box; while the transport is stopped no bar and the first pass. The multi-row drawing for 64 and 128 steps is gone. YES is not used (one way to switch on and off), NO closes the page, turns write through `track_settings_set_param` (only the turned value) or `track_settings_set`; the page does not call `mantra_sync`, by design (a page callback runs as the UI module, which may not claim or publish), so claims and masks are left to the module's tick. [PAGE] is not used by the page: it reaches the firmware, which changes the pattern page in grid recording (finding 212); the page follows through `dk_sequencer_page`. What plays now is decided once, in `mantra_track_current_steps` (page, Workbench "Now", previews). The code is `page_model.c` (pure), `page_view.c` (draws with the design system's components) and `mantra_page.c` (the one file that knows the input event, the view descriptor and the key names; the design system's `dk_focus` will replace its input code). The sequencer service got two calls for it, `dk_sequencer_page` and `dk_sequencer_position` (service 0.16.3). What it needs from other work:
- **The key rule (design-system.md section 15, shortcuts step 3):** the page returns 0 for the keys it does not use, so [PAGE] (in grid recording), PLAY, STOP, REC and TRK + trig work with the page open; a plain trig goes on to the stock screen under the page too and can change a step until the rule stops it at the page. Proposed line for section 15: "A module page lets the stock views have the pattern-page keys (PAGE in grid recording) and the transport keys by returning 0; only the keys a page declares are its own."
- **The input event change** (`pressed` to a flags word, `control` to a role, `size` and `id` on the view descriptor): only `mantra_page.c` changes.
- **Size (DN2 .dkm):** 17,856 bytes before the page, 30,604 with the list page, 29,716 now. The page costs about 11.9 KB, almost all of it the design system's inline components: the boxes of `dk_canvas_sub` 2.6 KB (every sub-canvas call is compiled in), `page_view_draw` with the title bar, knob cells, encoder and page dots inlined 2.2 KB, the knob glyph's frames 1.7 KB (the switch 0.14 KB) and `dk_glyph_frame_at` 0.4 KB, and mantra's own model and page logic 2.3 KB. The multi-row layout calls (`dk_layout_cols_sized`, `dk_layout_grid_cell`) went with the rows (-0.9 KB); nothing else the page names is unused, and components are not forked.
- **Not proven:** real hardware (HARDWARE-CHECKS.md step 8); the position call's step on hardware (the counter's phase against the audible step).

**A separate runtime item, open (owner: the runtime settings and module-UI owner):** workbench edits of module settings should work generally and safely while project settings are active. Today `module_ui` refuses every mutation when an overlay is loaded (`runtime/core/src/rs/src/package/module_ui/tick.rs:156`). The rule came with the first workbench settings contract (7568f18c4, 2026-11-23), with no recorded reason. A module's own writes already go through the overlay on the same UI task: the project image in memory, persisted to the `.dkp` on the project save, and through to the record.
- The fix routes workbench edits through the same `settings::module_put` path.
- It gives the compare-and-set revision to the effective value (whichever layer answers), not only the record's.
- It covers this with tests at the module-UI and overlay level.

### 12.9 The generator convention (Em, 2026-12-14; first part built 2026-12-16)

**Replaced (Em, 2026-12-31):** all generators are scripts ([generator language](generator-language.md) step 5). The `generator.toml` and C route described here is gone.

A generator follows one convention, modelled on shader playgrounds such as ShaderToy: a standard entry function, standard inputs, and declared parameters that become the controls.

- **Built (first part, 2026-12-16):** the layout, the standard function, the declarations and what patchkit generates, below, for the two existing generators. It did not wait for the key-handling steps of 12.7: nothing in it touches keys or the page. Mantra's lanes, its typed settings and its page work as before, and the patterns are the same (checked mask by mask against the old code, over every offset and map, density 0 to 128, length 1 to 128 and pass 0 to 63).
- **Moved to 12.8 (needs mantra's own per-track storage; the device page also needs the key steps):** the device and workbench UI built from the declarations, the per-track and per-generator value storage, `mantra.proto` and the Generators query, and the wasm preview. They read the table (`dk_generators`) and `workbench/gen/generators.ts` that exist now.
- **Layout:** one folder per generator, `generators/<name>/` (found by convention; the folder name is the name):
  - `generator.toml` holds the name, a label, a one-line description and `[[param]]` entries: name, label, kind (`value` with `min` and `max`, or `choice` with `choices`) and `default` (a number, or the label of a choice). A `value`'s `max` is a number or the word `"length"`: its largest value is then the length of the track it plays on (1 to 128; `min` is 0 or 1, the declared range for storage is up to 128, and the generated wrapper holds the value to the track's length; stored values are kept as written, so a longer track gets them back). At most four parameters per generator. Patchkit refuses, naming the file: more than four, a duplicate or invalid name, a name that is not the folder's, an empty choice list, a default out of range or not a choice, a `max` that is neither a number nor `"length"`, a `min` above 1 with `max = "length"`, a missing `generate.c`, a name that is a C keyword, text with `??` (a trigraph), and two choices that leave the same C name (the error names the file and the entry).
  - `generate.c` holds the standard function.
- **The standard function:** `void generate(const <name>_params *p, const dk_generator_inputs *in, uint8_t mask[16])`.
  - `in` carries the built-in inputs: pass number, track length and track index. The first version had named a seed too; nothing says where it would come from and no generator uses one, so there is none. `dk_generator_inputs` is passed by pointer and can grow when a generator needs one.
  - It is pure and deterministic: no SDK calls, no globals, no allocation. That is what makes a generator safe to load from a user, cheap to test (host tests over the function) and previewable.
  - Steps past the track length stay owned by `generators_mask` in mantra, which also limits the length to 128 steps.
- **Parameters are declared in the manifest, not in C** (no C macros in the SDK). Patchkit generates, from the `generator.toml` files, a typed params struct per generator (`p->density`, `p->map`) with an enum name per choice (`GRAVITY_MAP_BROKEN`), and the table of generators (`dk_generators`: name, label, description, each parameter's name, label, kind, range, default and choice labels, and the wrapper), as it generates `workbench_descriptor.h` from `workbench.toml`. `workbench/gen/generators.ts` holds the same declarations for the workbench page. That one declaration drives the C code, the device menu and the workbench page.
- **Several built-ins in one binary:** they cannot all export `generate`, so patchkit generates a wrapper per generator in a file of its own, which includes the author's `generate.c` under another name for `generate` (the one `#define` is in the generated file, never in the author's), so symbols and static helpers of two generators never meet. The wrapper, `<name>_generator(values[4], inputs, mask)`, takes the values as a plain array, clamps each to its declared range (a choice to its last label) and fills the typed struct. The author writes only the standard function; `generate.c` compiles inside its wrapper.
- **Storage:** values are stored per track and per generator (switching a track's generator keeps the other generator's values), in mantra's own settings keys, one per track (built, 12.8a).
- **The UI is built from the declarations:** the device menu (12.8) and the workbench page (12.4) list a track's generator, then that generator's parameters with their labels and ranges. Nothing in the UI is generator-specific; "variation follows generator" disappears, since each generator names its own parameters.
- **The preview runs the real generators:** the workbench compiles the same `generate.c` to wasm with its existing C toolchain. The preview needs no device and still has one implementation. The browser module build compiles the generated wrappers and table with a module's first C object (`pk_workbench_files` lists them as `sources`). Tried on 2026-12-16 (the real WebAssembly toolchain, `test-compile`): mantra builds there and its code, data and imports equal the native pack's byte for byte; only the header table differs, by the platform need `core/ui` that the native pack records from `requires` and the browser's one-module library cannot see (a gap for every module that requires a platform module, not specific to generators). The mantra case joins `test-compile` when that is closed.
- **User generators (12.6)** are scripts, not loadable units: see [generator language](generator-language.md).
- **Later, if a generator needs memory** (a mutating loop): an optional state buffer, the counterpart of ShaderToy's buffers. Not in the first version.
- **The two existing generators moved to this layout:** spiral (density, offset) and gravity (density, map: four-on-the-floor, offbeat-led, broken). The density of both is `max = "length"`: the slider of the workbench page runs to the length of the selected track, and the generator holds the value to it (a density above the length already meant the length, so the patterns are the same). Generators are found by name in `dk_generators` and stored by the hash of the name, so nothing depends on the order of the folders (the interim map of a lane's `generator` choice went with the lanes, 12.8a).
- **Size:** the first part took about a day; the rest is part of 12.8.

### 12.10 Freeze: record what mantra plays into the pattern (Em, 2026-12-14; design approved 2026-12-18)

A **Freeze** writes what mantra plays into the track's real trigs and turns mantra off for the track, so the result stays as ordinary trigs to edit. The service half is built (the trig edit below and `dk_sequencer_freeze_rests`); the mantra half (the gesture, the page) is built too.
- **What it does: mute, not clear.** Every trig the track's mask rests is **muted** (the firmware's own muted trig: the trig stays with its notes and locks and does not sound, the grid shows the stock look of a muted trig); the trigs that play are left as they are. A cleared step would lose its notes and locks, a muted one loses nothing and the user can unmute it by hand. A generator whose pattern changes every pass (spiral) freezes one pass faithfully. Where a pattern repeats on a cycle that a stock trig condition expresses (A:B), a later version may write conditions instead.
- **The gesture is the stock one, named Freeze** ([finding 213](../findings/213-euclid-freeze-and-trig-setters.md) section 1): on the Euclidean page FUNC held with the EUC on/off knob turned left runs the firmware's "FREEZE TRACK" (the generated pattern becomes trigs). Mantra's first cell is the ON knob: FUNC + ON turned left switches mantra off for the track and then freezes it (the track is still driven at that moment, released by the next tick); ON turned left alone only switches it off, as the stock knob does. The gesture is built in `page_model.c` (a turn left on ON with FUNC held on a track that is on and that mantra drives is an edit with `freeze` set), `mantra_page.c` (FUNC from the event's flags; the write turns the track off first, with the frame's revision, and calls `mantra_freeze` only when that write was made, so a stale revision or a failed store changes nothing and a refused mute leaves the track off and unfrozen, as ON turned left without FUNC does) and `mantra.c` (`mantra_freeze` calls the service for a track mantra drives, a refusal for any other). FUNC with any other cell or direction turns as without it. Freeze stays a gesture of the page's input (FUNC + ON turned left): shortcut bindings are key hold + press only, so a turn cannot be bound. Declaring Freeze as a trigger action in `dk_module_actions` with no key binding (listed in the shortcuts manager, bindable to MIDI per shortcuts.md 8.16), calling the same `mantra_freeze`, comes later, when the manager or MIDI binding lands. No code for it now.
- **The service call is `dk_sequencer_edit_trigs`** (plus `dk_sequencer_trigs` to read): three step masks, to set, to clear and to mute, applied through the firmware's per-step setters (finding 213 section 3), in the UI task, for a track the caller owns by the rule of the step masks. **The Freeze call is `dk_sequencer_freeze_rests(seq, track)`** (built, sequencer 0.16.5; the same checks, target and cost as `dk_sequencer_edit_trigs`, through one private path in the owner): it mutes the trigs that the mask the trig keys show rests, `TrigEdit::mute_rested(mask, list, length)` over `StepMasks::shown` (the mask in force in the pass playing now, the first mask while the transport is stopped: the one choice the key LEDs also use), indexed `step % list` by the one rule the interrupt uses. A track with no such mask has nothing to freeze: `E_STATE`, nothing changed. Mantra's own mask of pass 0 and the one in force are the masks it publishes. Steps that would change nothing make no call, so a Freeze made twice does nothing the second time. A set on a muted trig unmutes it (it keeps its notes and locks), so a frozen track can be given its trigs back. A step is refused (`E_RANGE`) at or past the smaller of the track's length (the wrap rule, a step list included) and the setters' length (the track's own in a mode other than 0, else the pattern's); the whole edit lands in the pattern that played when it began. No undo exists (the setters have none, UNDO CLEAR does not cover it).
- **No need of the project service.** The setters mark the project as changed themselves and queue the save form of each step (finding 213 section 5), so the project's "changed" byte and the saved project follow with no help; sequencer and mantra stay free of a hard need on it. Measured: a project saved after an edit and loaded again holds the edit.
- **One go, no state, and why.** One call edits one track completely, in the UI task, and returns the result. The firmware's setters notify the UI and the save mirror inside each call and cannot be batched (finding 213 section 3), so the cost is 1 to 4 ms a changed step: while the transport plays 128 steps hold the UI task for about 0.3 s (sets), 0.45 s (mutes) and up to 0.8 s (clears on DT2), emulator figures of section 11 of the finding. A version that spreads the edit over UI passes would need a state (the steps left, the track, cancel, what a pattern change in between means) and a rule for the edit changing while it is half made, all to save one stutter of the screen. Em accepted the cost: the call belongs to a deliberate action of the user (the Freeze gesture), one track per call, made in the UI task; a module's pass callback is fine for a few steps, never every pass.
- **While it plays** the interrupt reads a step without a lock. A step the mask rests never reaches the builder, so muting it cannot be heard; the other cases are analysed in finding 213 section 10: at worst one trig of the edited step sounds as before, as after or with part of its mute once, and nothing is read through a pointer that the setters move.
- **Tests:** unit tests of the rules (`TrigEdit`, the verbs over a fake pattern, the export checks) and one device test per device (`sequencer-trig-edit.device.test.ts`): the pattern data, the key LEDs, a save and load, an edit while playing.

### 12.7 Order

Done:

1. 12.1 track length (#1155; Syntakt #1257), 12.2 the generated descriptor header and the first part of 12.9, generators in `generators/<name>/` (#1262).
2. 12.8a settings per track and the workbench page (#1270).
3. 12.5 the rested steps on the trig keys, and the first pass of every start shaped (#1291).
4. 12.8 the device knob page, with `dk_sequencer_page` and `dk_sequencer_position` (#1319).
5. 12.10, service half: `dk_sequencer_trigs` and `dk_sequencer_edit_trigs` (#1323).
6. 12.10 Freeze in mantra (#1360): FUNC held with the On cell turned left turns mantra off for the track and then calls `dk_sequencer_freeze_rests` (the rested trigs muted).
7. Mantra on `dk_focus` and the design system's components (#1531); a plain trig press under the page is stopped by the view pool.

Next:

8. Em's hardware check (docs/HARDWARE-CHECKS.md, "Mantra, generative rests").

Later: 12.6 user generators, now [generator language](generator-language.md) (decided 2026-12-23, steps there); not planned here: M2 edits, Syntakt edits and the owner screen (section 9).

Related: mantra's generator settings become parameters, not value actions ([extensible architecture](extensible-architecture.md), Phase 3); [shortcuts](shortcuts.md) 8.17 describes the earlier form.

Shortcuts milestone c (the workbench list of every module's shortcuts with clash and stock marks, docs/plans/shortcuts.md) is independent and can go before or after 12.8.
