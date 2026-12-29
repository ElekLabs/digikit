# Modulation of module parameters: p-locks, LFO, slides, MIDI and storage

Marks: **[V]** verified here (a second agent checked the bytes), **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. DT2 OS 1.17, DN2 OS 1.12, Syntakt OS 1.42 (ST). Static study from decompiles and findings 36, 64, 100, 119, 121, 149, 180, 184, 185 and 196; no device run backs it. Addresses are DT2 unless a device is named.

## Question

Can the machines service (design-system section 13) let a module's parameters take part in parameter locks, LFO destinations, slides, MIDI CC and NRPN, and storage, with the stock firmware doing the work, and at which level (1 nothing to hook, 2 hooks, 3 own mechanism)?

## Shared facts

- The currency is the Sound-array index (the mirror index, row `+4`), not the parameter code. Locks, the LFO destination, sound and kit storage and the DSP frame all use it. **[V]** for the lock chain and the row+4 mapping: DT2 table 0x4020f59c, stride 0x3c, code < 0x113; DN2 0x400dbe28, stride 0x3c, code < 0x141; ST 0x400a5cc2, stride 0x34, code < 0x1f9.
- Live array: DT2 71 words (index < 0x47), DN2 101 (< 0x65), ST 71 per track on 13 tracks. **[V]** (bounds in the three lock setters and LFO ticks).
- Our module rows take mirror index `25 + slot + (slot>>2)*2` (DT2 slots 25..34, 10 saved slots DT2, 40 DN2), inside every bound above. **[V]** as a static fact; that a module knob is lockable end to end is **[O]**.
- Our rows are word-for-word clones of a stock template row (min, max, default, name, mirror index and kind word differ), so the value class and owner come with the clone. **[D]**

## Parameter locks

**DT2.** The pattern record (RAM pattern+0x17e50) holds 80 lanes of 0x102 bytes shared by all 16 tracks: byte 0 the index (0xff free), byte 1 the track, s16 values at lane+2+2*step (128 steps). Lane map at pattern+0x50a0, one char per `track*0x47 + index`. The setter `PatternParamLocksParamChangedInfo::ctor_dtor` 0x40040702 refuses unless track <= 0xf, step <= 0x7f, index <= 0x46 and value >= 0 (negatives rejected), then finds a free lane or fails ("Lock mem full!", `PatternParamLocks::vfunc_17` 0x40040c3c, string 0x4023bd20). **[V]**

Path from the page: `SoundParameterSet::vfunc_17` 0x4003c040 maps code to index with 0x400da03c (row+4), then jumps to 0x40054ad4, which checks step against the track length (0x40054a6c) and calls 0x40040702. `vfunc_18` 0x4003c0ac is the clear twin (0x40054b1a, 0x40040822). Index -1 fails the unsigned bound. **[V]** (the chain), **[D]** (clear twin).

Values are raw s16 of the live word (knob * 256, 15 bits, not 8-bit). **[D]**

**DN2.** The lanes are at pattern+0x17e50 too (`FUN_400de90c`), 80 of 0x102 bytes. **[D]** Same shape: lane map stride 0x65 (index <= 0x64), setter 0x4003ceee, observer 0x4003d428, `vfunc_17` 0x40037cb6 via 0x400dbe28, then 0x4004f8fe. Save/load 0x400de682 / 0x400de87c, ids < 0x6b. **[V]** (chain and bounds), **[D]** (save/load).

**Syntakt.** **[C]** Different storage: no lanes, no shared lane budget, and not "13 x 64 x 71": the setter 0x40017602 takes track <= 0xc, step <= 0x3f, index <= 0x46 and stores s16 at `track*0x2447` bytes + `(index + step*0x48)*2`, that is 0x48 (72) words per step. Clear 0x4001741e writes 0xffff. `vfunc_17` 0x40013446 (via 0x400a5cc2, then 0x40027fa2) has the DT2 shape. **[V]** for the setter and layout; the tail of `vfunc_17` past 0x40027fa2 and which path uses the "Lock mem full!" string (0x4024c995, 0x400177f4, 0x40018f7c) on a dense store are **[O]**.

**Lockability of module knobs.** The index test passes (25..34). The second gate is the template's value class: `FUN_4006a3d0` (bit 0 or 3 of the class object's word 0 means no p-lock, finding 64), so lockability follows the template (CFADE, LEV, PAN, TUNE stock-lockable; fx send rows not). A trig-held turn on a module knob, replay on the DSP voice, save/reload and pattern copy were never run. **[O]**

**Replay.** The step builder 0x400d6982 (ISR call 0x400d8200) carries lanes into the event aux list; lock apply does not use the T1 clamp (findings 149, 196). How an aux value for index 25..34 reaches the DSP voice frame is **[O]** (the frame copies 25..34, 35..48, 49..61, 64..68, finding 64). Save: lanes through a permutation to storage ids by 0x400dc6a0; indices 69 and 70 wrap to 0 and 1; load skips ids >= 0x4d (findings 36, 196). **[D]**

Hook points (DT2): vtable slots 17 and 18 of `SoundParameterSet` (0x401f2e60 + 4*slot; also Fx, Trig and Midi sets), the setter 0x40040702, the observer 0x40040c3c, the builder call 0x400d8200. **[D]**

## LFO destinations

**DT2.** `FUN_4013961e` runs once per DMA block (about 1500 Hz) from `vector_191_handler` 0x4002dd0c (call 0x4002e91c), its single caller, in interrupt context. 16 tracks x 3 LFOs. Per LFO it reads the DEST byte, skips it if above 0x46, and otherwise does `live = clamp(live + (depth - 0x4000) * 2 * out, 0, 0x7f00)` on the word at base (struct+0x22) + 2*dest. No row is read: no min, max, step, class or code. So any live index below the bound is a destination as far as the tick goes, 25..34 included. **[V]**

**DN2.** `FUN_40137a06` 0x40137a06 (handler 0x40025e36, call 0x400272d4); bound 0x64; same 0x7f00 clamp. **[V]**
**Syntakt.** `FUN_4011942a` 0x4011942a, only caller `vector_191_handler` (0x400a4b50), 0xd tracks, bound 0x46, same clamp. **[V]**

DEST value: code 78/88/98, mirror index 4/12/20, range 0..0x7f00, formatter kind 173. In kits the DEST byte is a storage-position id: the sound loader `FUN_400db3b2` maps it through the 77-entry table 0x40213b64 to a live index. So a stored destination is a slot, not a code (finding 36). **[D]** A stock project carries LFOs on machine knobs that survive a machine change (finding 180). **[D]**

Destination list (UI): `GroupedModDestListView` (0x40105044, paint 0x401050e8), built by `ModSetupView::vfunc_17` 0x40106504 / `vfunc_2` 0x401069ee via `FUN_401061b4`; the list is a `std::vector<logicalParamID_t>` returned by a `std::function` at view+0x194 (`FUN_40105a66`); the group header comes from row word 0 (`FUN_400da060`). DN2 classes 0x40106bdc and 0x40107ff8, ST 0x400df548 and 0x400e0946. **[D]** What fills the vector (per track, machine, page) was not traced and whether it offers module knobs is **[O]**; so is how the base value is restored between ticks (the delta is also stored per LFO at state-8) and the stored slot mapping on load.

## Slides

No stock slide mechanism found on any device: strings only, "LANDSLIDE" and a sample path, nothing else, on DT2, DN2 and ST. This is an absence argued from strings alone. **[D]** **[C]** The study's "SLEW codes 80/90/100" as the only smoothing is dropped: `fw str SLEW` returns no hit on all three, so no string backs it. Whether the sequencer builder 0x400d6982 interpolates between trigless locks is **[O]**. A module slide would be a new feature (service UI loop at UI-task rate, or a block-rate hook near the LFO tick) and would fight the LFO tick for the same live word. **[D]**

## MIDI CC and NRPN

**DT2.** MIDI input is task p7 (finding 184). The control-change handler `FUN_4011f5c4` (table entry 0x4021e6a8, runs when flag 0x429368f2 is set) calls `FUN_40121544` per matching track. Fixed CCs are handled inline (99 and 98 NRPN MSB/LSB, 6 and 38 data entry); the rest go to `ParameterSet` vtable slot 27, `SoundParameterSet::vfunc_27` 0x4003cf50, which calls `FUN_400dab9e` (track, machine type, filter type, cc): a cc up to 0x7f, per machine type (type <= 6, struct 0x43170668, stride 0x18) and filter type (<= 5, 0x43170530) `std::map` trees found by `FUN_401c64aa`, fallback array 0x4316fa64, type 5 also 0x4316f228. The NRPN twin `FUN_400dac80` (index <= 0x18e; tables 0x431705c0, 0x431704a0, 0x4316f428, 0x4316ebec). The result is accepted only if row word 0 (owner) is below 0x1f and its bit is set in 0x7003ffff. **[V]** The tables are RAM, built at boot; where is **[O]** (no xref).

**DN2.** **[C]** The per-type branch is `type <= 4`, not `< 7` (tables 0x42c67a84 and 0x42c6797c); the mask 0x1c00ffff and code < 0x141 are right. `vfunc_27` 0x40038bc6, lookups 0x400dc978 and 0x400dca5a, handler 0x40120f38. **[V]**

**Syntakt.** `vfunc_27` 0x40013dfa calls `FUN_400a6796`: for cc 0x10..0x19 and type <= 0x2c it reads the RAM table 0x43be1fe8 + (type*10 + cc - 0x10)*4, which yields a row index into the table 0x4022d83c (stride 0xd words, < 0x1f9); type 0x23 and track 12 take other default arrays (0x43be0660, 0x43be0ea0, 0x43be16e0 by track kind). Handler 0x40104258. **[V]** The owner test (< 0x31, or 0x3b and 0x3c) was not re-read: **[O]**. No outgoing path read: **[O]**.

Why added machine types are ignored today (patchkit.md:472): run-time types are 16 and above, so the per-type branch is skipped, the default array holds no machine-knob CCs, the lookup returns 0 and the owner mask rejects it. **[D]** (inferred; finding 100: a new type needs a row in each table).

Outgoing: `ParameterSet::vfunc_25` 0x4003bc6e (called through vtable +0x64 by `FUN_4003b570`): mode 0 sends CC from row+0x1c via `FUN_40121c74(track, cc, value>>1, 1)`; mode 1 sends NRPN from the s16 at row+0x18 or row+0x1a via `FUN_40121c2c`; -1 sends nothing (fx send rows). Our recipe writes the kind word into row+0x18, so a module knob may emit a number from its slot; untested on a MIDI wire. **[D]**/**[O]**

**[C]** (2026-12-24, [239](239-midi-cc-nrpn-lookup.md), [D]) The line above has the two swapped: +0x18 and +0x1a are CC numbers, sent by `FUN_40121c2c`; +0x1c is the NRPN number, sent by `FUN_40121c74`. The incoming part was right.

Hook points: `FUN_400dab9e`, `FUN_400dac80` (pure functions in the p7 task context), the owner mask through the template, outgoing through row data or slot 25. **[D]**

## Storage

- DT2 sound: 77 s16 at record+0x1c, a fixed permutation of the 71-word array (save `FUN_400db930` with table 0x40213640, load `FUN_400db24e` with 0x40213754, loader `FUN_400db3b2` through 0x40213b64). Raw s16, no range check. **[D]**
- DT2 kit: RAM 0x5574 bytes, file 0x5800, 16 tracks. The saver 0x400dbdca writes its last word (tail magic at +0x573a, ends 0x573e); the caller 0x400df66c advances 0x5800 per kit, so 194 spare bytes (0x573e..0x5800) per kit. **[V]**
- Kit hooks proven at save 0x400dbee4 and load 0x400db8be (finding 121); the fx service uses three hooks `cf.page.hook.fx_array.init_exit`, `.load`, `.save` (ports/fw/page.toml, DT2 and DN2 only) for 24 values plus one effect id per row in 28 halfwords (docs/design/digikit-registry.md). **[V]** (hook names).
- DT2 pattern: spare 0x15acc..0x15c00 (308 bytes by arithmetic, stride 0x15c00, tail memcpy of 0x28 bytes to +0x15aa4, raw tail memcpy hook 0x400dc8cc); that nothing else writes it is not fully traced. **[D]**
- DN2 kit spare (same layout and offsets per finding 196 s9) and ST kit spare (pattern track stride 0x499, locks dense 0x2447 per track) not checked. **[O]**
- Locks sit in the pattern record, 80 x 0x102 = 20.6 KB, and cannot be extended without a format change. Own lock storage would live in a digikit file keyed by project and pattern identity (findings 110, 168) and every pattern operation (copy, paste, clear, chain, the seven kit memcpy sites of finding 121, save-as, undo) would have to be mirrored. **[D]**

## Summary

| Concern | DT2 | DN2 | ST |
| --- | --- | --- | --- |
| Lock storage and naming | 80 shared lanes by index <= 0x46; `vfunc_17` 0x4003c040, setter 0x40040702 **[V]** | same, index <= 0x64, setter 0x4003ceee **[V]** | dense, 0x48 words per step, setter 0x40017602 **[V]** |
| Lock end to end for module knobs | untested **[O]** | **[O]** | **[O]** |
| LFO tick | vector 191, bound 0x46, clamp 0x7f00 **[V]** | bound 0x64 **[V]** | bound 0x46, 13 tracks **[V]** |
| LFO destination list, base restore | **[O]** | **[O]** | **[O]** |
| Slides | none by strings **[D]** | same | same |
| CC and NRPN in | RAM maps 0x400dab9e / 0x400dac80 **[V]** | 0x400dc978 / 0x400dca5a, type <= 4 **[V]** **[C]** | RAM array 0x43be1fe8 via 0x400a6796 **[V]** |
| CC and NRPN out | row +0x18 / +0x1c, slot 25 **[D]** | same **[D]** | unread **[O]** |
| Kit spare | 194 bytes **[V]** | **[O]** | **[O]** |
| Pattern spare | 308 bytes **[D]** | **[O]** | **[O]** |

## Recommendation per level

- Parameter locks: level 1; the firmware writes by index and our slots are in range. Device proof first. A wider value or own value class (level 2) buys little; own storage (level 3): no.
- LFO destinations: level 2; the tick is generic, the work is making the destination list offer module knobs and checking the stored slot maps back on load. Own LFO: no (`services/lfo` already extends shapes).
- MIDI CC and NRPN: level 2 on all three by answering the lookup functions for our types and setting the owner through the template; ST needs its own hook (array, not map).
- Slides: level 3 only (new feature); deferred.
- Storage: module values stay in the sound slots; the fx-style kit-tail hooks serve small per-module data (194 bytes per kit on DT2).

## Risks

1. The LFO tick (vector 191) and the p7 MIDI task are interrupt or task context where the park mechanism cannot protect hooks (finding 184): write tables lock-free and publish last.
2. The LFO adds to the live word each tick; a slide would fight it.
3. Mirror indices 25..34 are shared by all machine types: a lock or LFO stored for one machine meets another parameter after a machine change (stock has the same property).
4. Lockability and CC numbers come from the template row.
5. Lock storage is a project-file format (version 5/4 loaders, converters 0x400de220 and 0x400de420) that stock firmware must still load.
6. The 80 shared lanes (DT2, DN2) fill earlier on module-heavy tracks.
7. ST differs in CC tables and lock storage; DT2 and DN2 code does not port.

## Open for a device run

1. A trig-held turn on a module knob: lane, replay on the voice, save/reload, pattern copy (DT2, DN2).
2. Does the LFO DEST list offer module knobs; what fills the vector; how is the base restored; does an LFO on 25..34 move the knob.
3. Does a module knob emit CC or NRPN (row +0x18 high half = 0x10 + slot); does incoming CC 16..23 reach a module type.
4. Where are the RAM CC and NRPN maps built (0x43170668, 0x4316fa64, 0x43be1fe8); does answering the lookup suffice.
5. Which slots persist (coverage of 25..34 and 35..48 by the permutation tables); is the kit spare free on DN2 and ST; is the 308-byte pattern spare unused.
6. ST: the "Lock mem full!" users on a dense store, the owner test, outgoing CC, the kit tail.
7. Does the builder interpolate between trigless locks.
