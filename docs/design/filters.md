# Filters

Status: agreed with Em 2026-12-31, being built. Probes: lane filter-probe, "A filter module without a flash". Nothing built.

Marks: (code) read at file:line in /Users/em/src/digi/lanes/shot-loop; (find) finding 148 or 252, bytes not re-read; (plan) extensible-architecture.md; (inf) inferred; (O) open. Nothing was run.

**Core.** A filter is a module with a number in the sound's filter byte. A service `filters` answers the stock FLTR paths for numbers 16 to 31, sends type 6 or 7 to the DSP, and has one handler pair in entry 0 of the two stock handler tables.

## 1. Side by side

| | machines | fx | filters |
| --- | --- | --- | --- |
| Declares | `dk_module_machines`, parameters | `dk_module_effects`, parameters | `dk_module_filters`; parameters with `unit`, at most 2 |
| Number | sticky, `machines.types` (services/machines/src/type_numbers.rs:3-21) | none: a slot | sticky 16..31, `filters.types`, never evicted |
| Saved | machine byte, knob words of the sound | kit values in `.dkp`, route per project | filter byte; the sound's words of stock filter knobs 2 and 3 |
| Drawn | registry rows, own pages | pages in the effect views | stock FLTR page: descriptor row, list, name; curve by a module callback through the core |
| DSP call | flashed stub, slot, type scan of voice rows | flashed stubs, slots, effect rows | stock dispatch, table entry 0, row per voice |
| Take-down | type word first, or MISSING (voices/dsp/placeholder.rs:12-17); stays up | rows withdrawn; stays up | row emptied, acknowledged, freed; stays up |

Differences and reasons:
- No stub in the stage: the tables are data (find 252).
- No eviction: the owner's rule. Machines evict (type_numbers.rs:19).
- The DSP sees no number: only types 6 and 7 give S = 0 (find 252).
- The loader bound is patched from the card (`[[patch]]`, as services/machines/dks/module.toml:298-303). Machines' bound is flashed (runtime/platform/rows/module.toml:1121-1129).
- Guard report: all 32 diag words are taken (runtime/platform/dsp-link/README.md:22-41). (O)

**A service of its own** (plan 4.5; features table). Inside machines it is the special case the plan tests against.

**Shared now:** save and load of a number map go into `dkrt_sdk::sticky`, with "never evict" as a policy (copies: type_numbers.rs:113-143, lfo (plan), filters). The voice rule takes a second pool (runtime/core/fit/src/voice.rs:60-69).
**Apart:** DSP rows, guards, lifecycles (plan 5). No `selection` crate: each filter hook gets the type as an argument (ports/fw/filter.toml:8-53, 100-107).

**Sites both touch:** none is shared.
- Knob lookup: machines hook the entry; filters hook the `type <= 5` compare of the filter branch (find 148; bytes (O)).
- Frame: the filter byte has its own load (DT2 0x4002ebe8, find 148; DN2 (O)). Hooks in that interrupt exist (module.toml:242-258).
- No room at a site: relay with `chain`.

**Knob rows** come from the table `machine_param_rows`; its pool moves to the core so that two services draw from it (inf, (O)).

## 2. Identity
- The filter byte is the same case as the machine byte: the sound's own field for this fact, copied with the sound (find 148). No spare byte.
- Identity is hash24 of `<module id>:<filter id>`; map entry `hash24 << 8 | number`, device setting. A number never passes to another id. A 17th filter is refused by name.
- To the DSP (inf): type 6 when the DSP row of that voice names the same filter and is acknowledged, else type 7. The handler reads the raw type: 6 runs the row, 7 passes the sound through.

| Case | Result |
| --- | --- |
| Old project | types 0..5 pass every hook unchanged |
| Copied pattern, sound, kit | byte and words travel with the sound |
| Sound from the +Drive | keeps its number (O) |
| Module missing | MISSING, no filter, choice and values kept |
| Number not in the map | UNKNOWN, no filter, never bound |
| Modules in another order | numbers come from the map |
| A load without the service | choice kept, no filter |
| Stock firmware | reset to Multi-Mode (find 148 [V]); a save there forgets the choice |

`can_leave` is no once up, as machines (docs/ARCHITECTURE.md:118): sounds in memory hold numbers that stock cannot read.

**Another device.** The number is given by the device, so the same number can mean another filter on another device. The project therefore keeps, in its digikit data, the names of the filters behind the numbers it uses. When the two differ, the service goes by the name: it uses the filter with that name under the number of this device, or no filter with a message. It never plays a filter only because the number fits. Machines keep their numbers on the device alone today; the same rule is a follow-up there.

## 3. Knobs
- FREQ is stock: envelope and key tracking arrive in the cutoff (find 148).
- K1 and K2 are the sound's words of stock filter knobs 2 and 3 (#689: record words DT2 28 and 26, DN2 116 and 114). P-locks go by position; LFO and MIDI are added before the frame (find 148). End to end (O).
- Without the module, Multi-Mode reads them as its own knobs: valid range, other meaning. We write nothing on a change back.
- A set names the filter it saw (services/midi/README.md:36-41).

## 4. Lifecycle
- **Start:** hooks and the bound patch through the installer, all or nothing (ARCHITECTURE.md:143). The boot hook runs before the firmware's singletons (ports/fw/rtos.toml:204-213), so before the first project load (inf).
- **Table entries:** the installer owns both words. Put coefficients, then process; take back process, then coefficients. Process never runs without coefficients. Each is one aligned word and both values are valid code (find 252).
- **Who writes them:** the DSP loader of the system package, which owns the slots. A service declares `[[once]]` with an entry for install and one for removal. The loader lends the slot `fx_send` (run once in every block) for a moment: the routine writes the two words and goes on to the slot's former occupant, then the loader puts the slot word back. The routine may run more than once, so it is repeatable; its code stays until the DSP has acknowledged. Tried in the emulator on both devices with a hand-written routine, stock and our sounds bit-equal; the loader's part (300 to 600 bytes, always loaded, estimate) is not built.
- **The loader's bound** (the byte that resets an unknown filter type to Multi-Mode): patched by the system package at every start, not by the service. So a project that is loaded and saved WITHOUT the filters service keeps its choice. To prove: stock code is safe with a type of 16 or more when no service answers for it.
- **Module leaves:** empty its rows, wait for the acknowledgement (the link writes at the end of a block, dsp-link.inc:1-8), free. A sounding voice loses its filter at a block edge: plot it. Reload keeps the number; the entries stay.
- **Refused service:** nothing is written.
- **DSP restart:** the boot loader writes stock entries (find 252). Whether it happens while we run: (O).

## 5. DSP contract
- `coef(coef, cutoff, k1, k2)` and `process(coef, state, block, 32)`, one channel per call.
- Row per voice: filter and generation (below, "What the firmware does"). State per voice and channel, cleared on a new generation or after a block without filter. A `note` flag lets the module clear at a note (O: note start on DT2 without the machine's mark byte).
- DT2: 32 slots, each with its own state. A stereo sample is two of them, with the same coefficients.
- Guard as machines: finite, at most 8.0, repeated faults empty the row (services/machines/dks/dsp/dispatch-dn2.s:51).
- Cost: largest filter times all voices, less the stock filter it replaces (fit/voice.rs:1-7). Bank: 2,489 per voice and block (first draft, not re-checked).

### What the firmware does (find 256, [D])
- **Rows, DN2: per voice.** The firmware stages the filter for each voice, so a step with a locked sound can have another filter than its track. A row per
  track would give such a step no filter. So: a row per voice, filled where the firmware copies a sound to a voice (0x4002549c). To prove first: the link
  delivers it in time for 16 voices. Only if it cannot: a row per track, and the limit is told to the user.
- **Rows, DT2: per track.** The firmware stages the filter for each track, locked sounds included; both voices of a track read the same row.
- **Note start:** the trigger bit stands for one block, and on DN2 the voice record follows one block later. A new note = the trigger bit saved in the last
  block, or no call for this voice in the last block. The stage finds this out and tells the module; the module does not.
- **Stereo machines of ours on DN2:** the filter must run a second time on the right channel, with a state of its own; at most 8 voices are stereo in a
  block. The mark "this voice is stereo" lies in the flashed part, which does not give card code its address. Open: another way to that fact (for example
  from the machine's adapter, which is on the card, or an address known for each core at build time). If there is none, it waits for the one flash; until
  then a stereo machine of ours with a filter of ours is refused or played in mono, never with an unfiltered right side.

## 6. Syntakt
Later. The peer's filter call could be redirected from the card (find 252, (O)); MAIN's paths are not found. `[targets]` lists DT2 and DN2, so a filter module is refused by name. No facet before a second install exists. Never analog tracks, the FX track, the FPGA.

## 7. Kinds
`sdk/decl/kinds.toml`: kind, folder, service, unit table, DSP section. One integration test over every packed file (header, tables, id lock, DSP section per target, fit) replaces `services/machines/tests/artifact_packed_machines.rs` and `services/fx/tests/artifact_packed_effects.rs`.

## 8. Steps
1. **Device proof: no flash, no product code.** A test effect writes the entries (the trial of find 252) on a real DT2, then DN2: half level, bit-equal after take-back. It reads voice index and knob words. Small.
2. Kinds table and common test. Medium.
3. Contract, adapter and rewritten bank on the rig; measured cost; plot to Em. Medium.
4. Sticky map and voice rule moves, same bytes. Small.
5. `services/filters`, ColdFire side: chooser, names, knobs, save, copy, MISSING; no sound change. About 14 KB (estimate). Large.
6. `[[once]]` in the DSP loader, then the stage live: handler, entries, rows, guard. About 1 KB of DSP code (estimate). Hardware check.
7. Curve.

Tests: frame type, numbers and put order as unit tests; packed files in integration; device tests for chooser, save and PCM only.
Probes answered: the frame, rows, voice index, note start, stereo, +Drive and sound locks (find 256). Left: `param_code` bytes, leased rows, note start on DT2, converters of old records, SysEx import.

## 9. Foot guns
1. A stale row plays a wrong filter: type 6 only for an acknowledged equal row.
2. Freed code stays in a table: the installer owns both words and puts them back first.
3. A number means another filter: never evicted, and never reset by a load without the service (the bound above).

Left out: Syntakt, the chain opening (no reader yet), `selection`, shared coefficients per pair, own pages, freeing numbers, a warning on another device.

Rejected:
- Choice in `.dkp` with a stock byte (plan Phase 5 step 6): stock paths get only the type; copies lose it.
- 16..31 straight to the DSP: both stages skip (find 252).
- Only 6 and 7 as numbers: two filters.
- A slot of its own for filters (a flash), or a need for machines or fx (sideways).

Would change it: step 1 fails on hardware; DN2 rows are per voice with no track, so each stolen voice starts without filter.

## 10. For the owner

1. The number in the sound's own filter byte, as machines have theirs in the machine byte. Recommended: yes.
2. Module missing: no filter (recommended), or Multi-Mode with values that mean something else.
