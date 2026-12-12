# Sequencer stage 2, Change: trig shaping

Status: scoping draft for Em, 2026-12-12 (branch `plan/sequencer-change`, from PR #1069); Em's decisions of 2026-12-12 are folded in. Builds on [sequencer](sequencer.md) (the pipeline), [site-relay](site-relay.md) and finding 196 (the step path). Static evidence only: `fw.py` on DT2 1.17, DN2 1.12, Syntakt 1.42; nothing was run. Marks: **[D]** read once, **[O]** open (finding 196 convention).

## 1. Goal and design

Stage 2 lets modules shape a trig that Silence let through: play it only on some passes, with a probability, skip it, shift its note, scale its velocity or length. The service feature and SDK surface are called **trig shaping**; the first module is `trig-shaper` (`modules/tool/digikit/trig-shaper`).

**Decided (Em, 2026-12-12): rules, not callbacks.** No module code ever runs in the sequencer interrupt (vector 121, INTC level 2, up to 16 builder calls per tick). The core attributes a fault, but a stray write, a hang with interrupts masked or a slow tick still takes down playback, and ColdFire has no MMU. docs/ARCHITECTURE.md "Calling module code" already says callbacks run on a task. So a module writes declarative rule words from a task; service code applies them in the interrupt. Module callbacks in the interrupt are not built.

The dynamic path stays: the module rewrites its rules from task context, for example once per bar, through a bar clock (`dk_sequencer_on_bar`, a task callback through `ModuleCallback`, like shortcuts' `on`). The rule table is the same data; the line is "rules a task can write", not "code in the interrupt".

What rules can say: every Nth pass, pass k of N, first pass, probability, skip, relative note, velocity and length changes, a random spread, "only if the previous trig played" (one service bit per track). What they cannot: a computed function of live state, another track's note, arbitrary maths. Failure mode: a wrong rule changes what plays (indices checked, values clamped), never a crash; a late module leaves the previous rules in force.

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

Consequence **[D]**: a panel-placed trig has a note record (DN2 measurement, finding 196 s14), so writing event+0x26.. alone is not enough. An edit must set event+0x20 to -1 and write all three bytes from the record. **[O]** whether the event's consumers honour idx = -1 with filled bytes, and the record's velocity and length bytes (255 may mean "track default"). This is the main firmware risk for edits, and why a consumer check sits between the milestones (section 7).

### 2.3 Pass counting

The stock condition code evaluates "every Nth pass" as `pass % N == k` over a per-track u32 counter that `pass_wrap` bumps (DT2 0x44e6669c, the first read in `FUN_401385e4` **[D]**; DN2 0x4463fcbc, Syntakt 0x444db318, the same first read **[D]**). The service reads the counter and needs no module code. Declare `cf.sequencer.value.pass_counter` for DN2 and Syntakt (today DT2 only). **[O]** the counter's value for a step on the pass boundary, settled by the device test. The service must not call the stock evaluator: it writes per-track "last result" state (DT2 0x44e66669) that the user's own conditions read. A trig dropped before the builder never updates that state, as a Silence drop already does **[O]** whether that matters for neighbour-style conditions.

Stock offers every-Nth conditions up to 8 and a step probability. Trig shaping adds periods past 8 with phases, rules that never touch the pattern, and note, velocity and length variation.

## 3. Feature placement

| Feature | Stage | Site | Devices |
| --- | --- | --- | --- |
| every Nth pass, pass k of N, first pass | Change gate | call site | all three |
| probability, skip | Change gate | call site | all three |
| note shift, velocity and length change, spread | Change edit | call-through or exit | DT2, DN2; Syntakt **[O]** |
| nudge (timing) | Change edit | out_time pointer, argument word 5 | **[O]**, later |
| ratchet, retrig, roll | Repeat | schedule site, DT2 0x400d82fe | DT2 only declared; clone proven in the emulator **[D]** |
| generate a trig on an empty step | Create | event alloc and schedule | later |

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
| `ShapeBanks` | the shape rules per holder; task side | per holder (8, as `HOLDERS`): two banks of rule words per owned track | `open(consumer)`, `write(consumer, track, step, rule)`, `publish(consumer)`, `clear(consumer, track)` |
| `ShapeRule` | one rule word (8 bytes): decoded fields, no state | period, phase, probability, skip, note delta, velocity delta, length delta, spread | `decode(word)`, `gate(pass, prng) -> bool`, `edit(&mut Edit)` |
| `ShapeTable` | the published pointers the interrupt reads, a `Shared` static like `DKRT_SEQ_SILENCE` | one pointer per track (one owner per track) | `publish` (owner only), `lookup(track, step)` |
| `Change` (exists, empty) | stage 2 run by `TrigPipeline` over the statics | none | `admit(core, &TrigBuild) -> Verdict`, `edit(core, &TrigBuild, event)` |
| `ShapeRandom` | the stage's own generator, never the firmware's PRNG state | one u32, seeded at start | `next(core)` |

Interrupt code never enters `ShapeBanks` or `TrackOwners`; it reads `ShapeTable` inside one masked section, as `Silence::admits` does. Because a track has one owner, the table is one pointer per track, not per holder. Absolute "set" edits are allowed within one owner (order no longer matters across modules).

Trig-shaper module (`modules/tool/digikit/trig-shaper`, policy only): owner `Shaper` holds its rules per track and step; verbs `set(track, step, rule)`, `clear(track)`, `reroll(track)`; each change calls `dk_sequencer_shape_write` and `dk_sequencer_shape_publish`. Input and editing UI come from the shortcuts service and a page, as track-solo did.

## 6. Resources and conflicts

- **Shape banks.** A bank is 128 steps x 8 bytes = 1 KB per owned track, double-buffered (write the inactive bank on a task, then swap the pointer in one masked write). All 16 tracks is 32 KB with the double buffer, one owner per track, so no per-holder multiplication. **[O: the service's memory budget]**. The service declares a counted resource `shape_tracks` in `module.toml` `[[service.resource]]`, N sized from the budget (start with 16). Packing it is RC3 work; until then `claim` refuses past N with `E_DECL_FULL`.
- **Event pool.** Change allocates nothing: gates drop before the builder, edits change the event in place.
- **Tick budget.** No per-module code, so no `tick_budget`. The service's cost is declared once: one table lookup per trig, O(1), about 60 instructions. The bound is a gate, not a test.
- **Two modules on one track.** Refused at claim (section 4).
- **Reload.** As Silence: a module detaching releases its tracks and banks; no state carries over a service reload; the module re-claims in `init`.

## 7. SDK surface

Handle based, as `dk_sequencer_open` and `dk_sequencer_skip_tracks`; no C macros, plain functions, per-surface versioning (`services/sequencer/dks/surface.toml`):

```c
int dk_sequencer_shape_claim(dk_sequencer_t *seq, uint16_t tracks);
int dk_sequencer_shape_write(dk_sequencer_t *seq, uint8_t track, uint8_t step, const dk_shape_rule_t *rule);
int dk_sequencer_shape_clear(dk_sequencer_t *seq, uint8_t track);
int dk_sequencer_shape_publish(dk_sequencer_t *seq);
int dk_sequencer_track_owner(dk_sequencer_t *seq, uint8_t track, uint32_t *owner);
```

`dk_shape_rule_t` is a plain struct with fixed-width fields and a `size` field first. Errors as the skip call: `E_CONTEXT`, `E_RANGE`, `E_DECL_FULL`, `E_BUSY`, plus `E_CLAIMED` for a track another module owns (the log record names that module). Additive, so a runtime patch bump (site-relay 3.9).

## 8. Milestones and build order

Order decided by Em:

| Step | Content | Payoff | Confidence | Size |
| --- | --- | --- | --- | --- |
| **M1: gates** | | | | |
| 1 | Port rows: `pass_counter` on DN2 and Syntakt, a `step` accessor on `TrigBuild` for all three | enables gates everywhere | high | 0.5 day |
| 2 | `TrackOwners`, `ShapeRule`, `ShapeRandom`, `ShapeBanks`, `ShapeTable`, `Change::admit` (gates only), unit tests | every Nth, 1 of N, probability, skip | high | 2 days, about 600 lines |
| 3 | SDK calls, `surface.toml`, generated exports, claim resource, fixture module | modules can write rules | high | 1 day |
| 4 | `trig-shaper` (gates), device test on DT2 and DN2; Syntakt by hardware check (relay test runs there) | first shippable feature | high on DT2/DN2, medium on Syntakt | 2 days |
| **Check** | | | | |
| 5 | Firmware check of the consumers of the built event: static read, plus one emulator check on DT2 (idx = -1 with filled bytes) | settles the note-record risk (2.2) | medium | 1 day |
| **M2: edits** | | | | |
| 6 | Call-through spike (resolve `build_trig`, edit the event; exit site as fallback) in the assembly tier, then `Change::edit` (note, velocity, length) and device test on DT2 and DN2 | edits | medium after step 5 | 3 days |
| 7 | Syntakt edits, after its event layout is established | parity | low (**[O]** layout) | 1 to 2 days, may stay gate-only |
| **Later** | | | | |
| 8 | Bar clock (`dk_sequencer_on_bar`) and a rerolling mode | dynamic shaping without interrupt code | medium | 1 day |
| 9 | **Bake**: write the resolved result into the recorded trigs and release the rule. Fixed offsets bake exactly; per-pass gates (probability, every Nth) either freeze one outcome or map onto the firmware's own trig conditions where an equivalent exists, checked per device. Needs a pattern-write path, probably through the project service, so it is its own milestone | keep a shaped result | low until the write path is read | own milestone |
| 10 | **Owner screen**: a sequencer screen to choose, per track, which module owns it (none, trig-shaper, a generator), over `TrackOwners::owner` | user control of combination | medium | follow-up |

Total for M1 and the check about 6.5 days; M2 about 4 to 5 days. M1 has high confidence on DT2 and DN2. **Confidence for the edit site is low-to-medium** until step 5: the call site and the exit join are verified by reading, but the idx rule and the Syntakt layout are open.

## 9. Tests (pyramid)

- **Unit** (`FakeCore`, no firmware): `ShapeRule::gate` over pass counters (period 1..16, every phase, first pass); probability with a seeded `ShapeRandom` (rate over many draws, extremes 0 and 100); `Change::admit` and `edit` over a fake frame (silenced track wins; deltas clamp; step 128 and track 16 refused); `TrackOwners` (second claim refused and names the owner, release on detach, shared with a generator claim); `ShapeBanks` (claim refusal at the limit, publish swaps whole banks).
- **Assembly or integration** (real service `.dks`, no firmware): the relay row with the new hook loads, a claim and publish reach the `ShapeTable` static, a detach clears it. The call-through spike lives here (M2).
- **Device, SHARC devices (DT2, DN2)**: `trig-shaper` test beside `sequencer-audio`: a trig on every step sounds on all steps; "every 2nd pass, phase 1" gives the tone level on alternate passes only (PCM per pass window); probability 0 gives silence, 100 changes nothing; unloading the module restores the stock sound. M2 adds a note shift of +7 moving the tone to the expected bin. Waits are on emulated time and the pass counter, never wall time. The asserts name the reason: the firmware's pass counter and builder decide what a pass is.
- **Syntakt** (no SHARC audio): the relay test runs there (a gate drops a trig, seen as the builder not returning an event through a service-owned counter word readable by symbol); sound is a hardware check at the end of M1, added to the running Syntakt checklist.
- Not tested: rule-word layout against itself, the surface text, the tail recipe bytes (a gate command).

## 10. Decisions for Em

Decided 2026-12-12:

1. **Rules, not callbacks** (option A). Module callbacks in the interrupt are not built; the dynamic path is rules rewritten from a task.
2. **Name:** trig shaping, `dk_sequencer_shape_*`, module `trig-shaper`.
3. **Order:** M1 gates, then the consumer check, then M2 edits, Syntakt edits last. (Also decided; kept here for the record.)
4. **Combination:** per-track ownership, no composition; Silence stays a union.
5. **Overlay only:** rules never write the pattern; unloading restores playback exactly.

Open (**[O]**):

- The service's memory budget for shape banks (sets `shape_tracks`).
- Syntakt's event layout, and so whether Syntakt edits are possible.
- Nudge (micro-timing) through the out_time pointer: whether it is in scope, and its site.
- Whether skipped trigs may leave the user's neighbour-style condition state un-updated.
- Whether `TrackOwners` moves into the core's resource ledger once RC3 packs resources, or stays a service check.
