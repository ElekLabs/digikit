# Sequencer stage 2, Change: trig shaping

Status: revised for Em, 2026-12-12 (branch `plan/rhythm-generators`): the first module is now `mantra`, with pluggable generators (section 1.1). The first draft merged as #1105. Em's decisions of 2026-12-12 are folded in. Builds on [sequencer](sequencer.md) (the pipeline), [site-relay](site-relay.md) and finding 196 (the step path). Static evidence only: `fw.py` on DT2 1.17, DN2 1.12, Syntakt 1.42; nothing was run. Marks: **[D]** read once, **[O]** open (finding 196 convention).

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
| ratchet, retrig, roll | Repeat | schedule site, DT2 0x400d82fe | DT2 only declared; clone proven in the emulator **[D]**. Each stage needs one declared capability in `[capabilities]`, since the anchors are DT2-only **[O]**; converts with the facet work (service shape 2.9, step 4) |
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
- **Capability, not error:** the Syntakt track length must become a declared device capability in `[capabilities]` (`devices/*.toml`), so code branches on the capability, not on `E_NOT_FOUND`. `E_NOT_FOUND` stays only as a guard, and mantra's fallback of 16 comes from device data **[O]**. This converts with the facet work of the Syntakt/machines session (service shape 2.9, step 4).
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
- **Route:** a hook at the per-key LED setter of the grid refresh (sites for all three devices in [finding 205](../findings/205-trig-leds-and-trig-writes.md), **[D]**: read once, not yet tried on the emulator) takes mantra's mask through the sequencer service and passes another colour for rested steps.
- **[O]** whether a module view may drive the trig LEDs directly while it is open (an LED API in core/ui), which would avoid the hook while the page is shown. A static read decides which, first.
- About 2 to 3 days; medium confidence.

### 12.6 Later: generators made and uploaded by the user

Generators become their own small loadable units in the 12.9 layout (a generator module kind), found by their standard entry, instead of entries compiled into mantra's table. The workbench could then build a generator from a template and upload it, and the editor (12.4) lists it like the built-in ones. Its own milestone, with its own plan.

**Direction (Em, 2026-12-16): users write generators as text, not C. Parked for now:** nothing here starts, the trial included, until Em picks it up. This replaces loading users' C as the first goal; C stays for the built-in generators.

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
- **On/off first (Em, 2026-12-14):** each generator page starts with an on/off control, drawn as a toggle glyph once the design-system components land. "Toggle this track's generator" is also a trigger action (docs/plans/shortcuts.md 8.8b), so it can be bound to a key chord, or later a MIDI note, and used without opening the page.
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

**Built, device side (2026-12-16; the SolidJS page is the next step):**
- **Per-track settings** (`track_settings.c`, the one owner of the keys `t0` to `t15`; the codec is `track_value.c`): one value per track, `version 1 | flags (bit 0 on) | chosen generator (FNV-1a of its name, 4 bytes) | group...`, a group being `generator hash 4 | count 1 | (parameter hash 4 | zigzag varint)...`. A group holds every value the user wrote for that generator, equal to the declared default or not (a saved project does not change when a default does); a value never written reads as the default. A generator and a parameter are known by name and the declaration can change under stored values. The groups are in the order the generators were chosen, the chosen one first. Unknown groups and unknown parameters are carried over whenever the value is written again, as far as they fit; a missing, short, newer (another version byte) or not well-formed value, or one over 128 bytes, reads as off; each value is held to its declared range when it is read. A track with nothing set holds no entry. **Size:** at most 128 bytes a value and 21 bytes of key and record header: 16 tracks at most 2384 of the 8192 bytes of the record; with spiral and gravity at most 39 + 21 a track when every value is stored (960 bytes in all). When a write would pass the limit, the generator being set comes first and the groups of the generators chosen longest ago (the last ones) are dropped, never the chosen one's. A request that names no generator turns a track on or off and keeps the stored generator and values (the way for a track whose generator is gone).
- **No cache:** every read goes to `dk_settings_get` (the project overlay answers for the current project). The module's tick reads each track once a UI pass (16 gets of at most 128 bytes, each a lookup in the record and a parse of about 10 bytes; before, 12 gets), and a pass reads one track again. That is the same order of work as the three lanes and needs no rule for when the answer is stale. The **revision** is the FNV-1a hash of all tracks' stored bytes, so it changes with a write from the page, the device or a project switch and needs no state.
- **`workbench/mantra.proto`** (one service; the methods of the first build, before fix round 3: `GetGenerator(index)` with all its parameters, 751 bytes at most, `GetTracks` 586, `SetTrack` request 73 and reply 79, `GetState` 556, `Preview(track)` 654; they are now `GetGenerator`, `GetParam`, `GetTracks`, `SetTrack`, `GetState`, `Preview(track, passes)` of 167, 512, 706, 94, 652 and 654 bytes at most). 32 masks fill 640 bytes of the 870. Values in a request or reply are positional in the declaration of the generator the message names (the page reads the declaration of the loaded module first).
- **Set rules:** the request carries the generator, the new values and the revision the page saw. A track that already holds exactly that answers success whatever the revision and writes nothing; otherwise another revision answers `changed` with the current settings and writes nothing; otherwise the value is written and the reply holds it and the new revision. A value given in part (fewer than the generator declares, none to only choose the generator) keeps the track's stored values for that generator, so switching back keeps them.
- **An edit is heard in the next pass.** The mask of pass N + 1 is published when pass N is heard, from the settings then. When a driven track's settings change after that, `mantra_sync` (the tick, and the end of a `SetTrack`) publishes the mask of pass N + 1 again at once (the service replaces a pending mask, `step_masks.rs`). `Preview` returns what will really play: entry 0 the mask in force, entry 1 the published one, then the ones the settings give now. The first pass after a claim plays as programmed (nothing was published; pass numbers count from 0 in the preview until the first pass is heard); after a transport stop and start the pass numbers begin again, the service keeps the mask in force until one published for the new pass comes, and the first pass event publishes pass 1. An edit that lands after a pass began but before mantra was told publishes for a pass that has begun: the service drops it as late, the mask in force stays, and mantra's own pass event publishes the next pass from the new settings, so that edit is heard one pass later.
- **Every voice track can be on;** a track whose stored generator is gone plays as programmed and keeps its value; a track another module owns is not driven and is reported in the state (`blocked`), tried again each UI pass.
- The three lanes, `lanes.c`, the lane settings and `workbench.toml` are gone (saved lanes are not converted), and so is the interim name map of `generators.c`: a generator is found by name in `dk_generators`. The device page lists the driven tracks with the generator and its first value; its key handling is unchanged.
- **Device proof:** `rested-steps-silent` on DN2 and `key-capture` on Syntakt pass. The `.dkm` grew from 6792 to 15560 bytes (DN2); with the fix round it is 16512 (image 12640 of which 12100 code, bss 1008, relocations 3008, imports 544, registry 148). Code by owner (12100 bytes): the generated query codec and wire helpers 5000 (the five request decoders, the reply encoders folded into the five `call` functions, the `Track` and `Param` encoders; only the directions the module uses are linked), the per-track storage (`track_value`, `track_settings`, `name_hash`) 2560, the query handlers and the preview 1300, the device page 750, the generators 810, mantra's policy, `init` and the tables 1670. There are no large buffers in the image (the state of 16 tracks is in bss).

**Built, workbench page (2026-12-16, uncommitted in lane mantra-workbench):** the SolidJS page (`modules/tool/digikit/mantra/workbench/`), a `Slider` in `@digi/module-ui/ui`, a preview without a device and the store and page tests; see the module README. A track whose generator is gone can be turned on and off (a request with no generator). Fix round (same day): every written value is stored (a saved project follows no default), 128 bytes a track with the oldest-chosen groups dropped first, an edit published again at once, the density range follows the track length (`max = "length"`, kind 2 in the query), the preview returns what will really play, and the page's store is split into the reads and the edits.

**Fix round 3 (2026-12-16, same lane, uncommitted):**
- **Declarations the messages could not carry.** `GetGenerator` gives name, label, description and the parameter count; `GetParam(generator, param)` gives one parameter with up to 16 choices of 24 bytes (512 bytes at most). The limits of a `generator.toml` (24 bytes of name and label, 96 of description, 4 parameters, 16 choices) are in one place, patchkit's `generators/limits.rs`, which refuses a declaration beyond them naming the file and the entry and writes `generator_limits.h`; `mantra_queries.c` has a `_Static_assert` for each message field that holds one, and nothing is cut in C (a text that does not fit answers `DK_E_RANGE`). `mantra.proto` had not shipped, so its methods were renumbered.
- **A held control** (`ParamRow`) gives its hold back on pointer end, cancel, blur, a change of track and when it goes away; `TrackEdits` queues the write before the draft shows, so a control that disappears as the draft appears finds it waiting.
- **A revision for each track:** `Track.revision` is a hash of the track's stored bytes and `SetTrack` names it; the revision of all the settings stays for polling.
- **A chosen generator** shows no controls and takes no edit until the device has answered with what it stored for it.
- **Generators are read once** at open: the shell mounts the page again for a new module instance (`runtime-module-pages.ts` makes a new page for a new `uiInstance`, `WorkbenchShell.tsx` shows it with a keyed `Show`), so no re-read is needed in the store.
- **Strip** draws the steps of the track's length (`Driven.length` in `GetState`) with a text alternative. **Cost:** `Preview` takes `passes` (the page asks 8); a preview with no length is asked again only when `GetState` gives a new length, a failed one after a second; a length change refreshes the preview and the ranges also while stopped; `claim_refused` is logged once for each track.
- **Size and proof:** the `.dkm` is 17552 bytes (16512 before the round; `GetParam`, the per-track revision and the length in the state). `rested-steps-silent` passes on DT2 and `key-capture` on Syntakt.
- `mantra_module.c` keeps `workbench_descriptor.h` and its registration: the descriptor (no settings) gives the page its instance, as in project-manager. The generated files of `workbench/gen` (`workbench_queries.h` too) are kept fresh by the module's `workbench-ts-check` (level integration, merge gate), which reads everything in `workbench/` and the generator files.

**A separate runtime item, open (owner: the runtime settings and module-UI owner):** workbench edits of module settings should work generally and safely while project settings are active. Today `module_ui` refuses every mutation when an overlay is loaded (`runtime/core/src/rs/src/package/module_ui/tick.rs:156`). The rule came with the first workbench settings contract (7568f18c4, 2026-11-23), with no recorded reason. A module's own writes already go through the overlay on the same UI task: the project image in memory, persisted to the `.dkp` on the project save, and through to the record.
- The fix routes workbench edits through the same `settings::module_put` path.
- It gives the compare-and-set revision to the effective value (whichever layer answers), not only the record's.
- It covers this with tests at the module-UI and overlay level.

### 12.9 The generator convention (Em, 2026-12-14; first part built 2026-12-16)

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
- **User generators (12.6)** use the same folder layout, uploaded as their own loadable unit. Mantra finds the standard entry by name, as the loader finds `dk_module`.
- **Later, if a generator needs memory** (a mutating loop): an optional state buffer, the counterpart of ShaderToy's buffers. Not in the first version.
- **The two existing generators moved to this layout:** spiral (density, offset) and gravity (density, map: four-on-the-floor, offbeat-led, broken). The density of both is `max = "length"`: the slider of the workbench page runs to the length of the selected track, and the generator holds the value to it (a density above the length already meant the length, so the patterns are the same). Generators are found by name in `dk_generators` and stored by the hash of the name, so nothing depends on the order of the folders (the interim map of a lane's `generator` choice went with the lanes, 12.8a).
- **Size:** the first part took about a day; the rest is part of 12.8.

### 12.10 Bake: record the generated trigs into the pattern (Em, 2026-12-14)

A bake writes what mantra plays into the track's real trigs and turns mantra off for the track, so the result stays as ordinary trigs to edit.
- **What a bake keeps:** the current pass's mask, or a chosen pass from the preview. The rested steps' trigs are cleared and the playing ones kept, with their locks as they are. A generator whose pattern changes every pass (spiral) bakes one pass faithfully. Where a pattern repeats on a cycle that a stock trig condition expresses (A:B), a bake may write conditions instead; that is a refinement, not the first version.
- **Bake is a trigger action** (shortcuts.md 8.8b) with a default key binding, and a page command.
- **What the firmware does today** ([finding 205](../findings/205-trig-leds-and-trig-writes.md), DT2, **[D]**): its setters keep the note records right, so a bake calls them. Trig edits have no undo; UNDO CLEAR restores a one-slot clipboard of the whole track. What marks the project as changed is **[O]**.
- **The risk:** a safe pattern-write path. It writes the trig bits and the note records (2.2), goes through the project service so the project's dirty or save state and undo stay correct, and never writes mid-pass (the bar line or a stopped transport). Start with a static read of how the firmware itself writes and undoes trigs (the panel's trig toggle and its undo), and settle whether undo can cover a bake.
- **No hard need on project:** bake must not make the sequencer service or mantra hard-depend on the project service; both work without it. Either the bake path sits where a hard need on project is acceptable (for example a separate bake module), or it uses a soft need (today's meaning: never refuses its consumer, used if loaded; load-if-available is deferred, docs/plans/shortcuts.md 8.8b). Decide when 12.10 is planned **[O]**.
- **Tests:** unit tests of mask to trig bits over a fake pattern; one device test that a baked track with mantra off sounds like the generated pass.
- Its own milestone, after 12.8 and 12.9. It is the mantra form of item 9, Bake, in section 9.

### 12.7 Order

1. 12.1 track length: merged (#1155). 12.2 alongside: done (2026-12-16), with the first part of 12.9 (generators in `generators/<name>/`).
2. The key-handling steps the editor waits on (docs/plans/shortcuts.md section 8.13): step 1, key capture (merged, #1189); step 2a, action and key-binding tables (merged, #1212); step 2b, the service binds from the tables (PR #1222); step 2c, key capture in Rust (PR #1230); then step 3, view-scoped tables, and step 4, opt-in pass-through, the encoder hook and mantra's page using them.
3. 12.3 and 12.4 as one step (12.8), with the generator convention (12.9): the device page as the editor, per-track configuration, the workbench mantra page with the wasm preview. The first part of 12.9 is done. Done 2026-12-16: the per-track storage, `mantra.proto` with the preview (12.8a, device side). Next: the SolidJS workbench page on those queries, which touches no keys. Only the device page waits for steps 3 and 4 of item 2.
4. 12.5 the effective pattern on the LEDs.
5. 12.10 bake.
6. 12.6 later, planned separately.

Related: docs/plans/shortcuts.md 8.17 (actions and binders) describes how mantra's generator parameters become value or choice actions later; docs/design/domain-model.md (draft, Syntakt/machines session) is related.

Shortcuts milestone c (the workbench list of every module's shortcuts with clash and stock marks, docs/plans/shortcuts.md) is independent and can go before or after 12.8.
