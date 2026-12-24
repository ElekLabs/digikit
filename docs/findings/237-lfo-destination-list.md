# What puts a parameter into the stock LFO destination list (DT2 1.17, DN2 1.12, Syntakt 1.42)
Marks: [D] read once in image bytes, [O] open.

1. Filter. T1 row word +0x24 (word 9), accessor DT2 0x400da688 (T1 0x4020f59c, stride 0x3c, 0x113 rows), DN2 0x400dc472 (T1 0x401f83a4, 0x141 rows), ST 0x400a66e2 (T1 0x4022d83c, stride 0x34, 0x1f9 rows). List builder DT2 0x4003d9a2 (DN2 0x4003951e, ST 0x4001471c): for mirror idx 0..0x46, code = vfunc_20 -> 0x400da3a2 (our hook mf_typearg), keep when (mask & ~T1[code].w9) == 0. The mask comes from the DEST row's own w9 in SoundParameterSet::vfunc_9 (DT2 0x4003dd88, same in Fx/Midi sets, DN2 0x40039904, ST 0x40014ad8): bit18 -> 0x1e00 (LFO1), bit17 -> 0xe00, bit16 -> 0x600. DEST rows DT2 0x4e/0x58/0x62 = 0x40000/0x20000/0x10000 [D]. ST has two LFOs: rows 0x59 (0x20000 -> 0xe00), 0x63 (0x10000 -> 0x600). Row classes: 0x1e00 passes all three LFOs, 0xe00 LFO2/3, 0x600 LFO3, 0 never. Only users of w9 are these 9 call sites (list, validator, vfunc_9 of Sound/Fx/Midi sets); none from p-lock, mod wheel or velocity [D]. Machine type, track kind and code range are NOT compared. Confirms issue #1464.

2. Our rows. recipe word 9 = 0x24 = copy template's w9 (devices/digitakt-ii.toml:224; DN2 :218; ST :284). lower_param_row (services/rows/src/lib.rs:40) replaces words 1,2,3,4,6(high half),7,10,12 and copies 0,5,8,9,11,13,14. Template w9:
 DT2: encoder 0xcc = 0 NO; fader 0xd1, pan 0x47, onoff 0x32, tune 0xca, play 0xcb = 0x1e00 yes; slot -> encoder (lower.rs:186 maps ROW_SLOT to the encoder template) = NO. So only the default glyph and slot knobs are missing.
 DN2: encoder/play 0xd5, fader 0xd7, pan 0x47, tune 0xee = 0x1e00 yes; onoff 0xdd = 0 NO; slot -> encoder yes.
 ST: all templates 0xd5/0x9e = 0xe00, passes both LFOs, yes [D from the row words]; the ST lookup hook (list code for 25..34) not read [O].
 Rows 0xcc vs 0xd1 differ in the built row only in w8 (+0x20: 0x117 vs 0xcf) and w9. Everything else (default 0x6400, 0x12ffff/0x17ffff, 0x81/0x87, names, string pointers) is replaced by the recipe. w8 low half goes into a 6-byte message via FUN_400d357c (ObPluginCommunication, type 0x30), meaning [O]; swapping the template would change that id.

3. Survival. Loader FUN_400db3b2 maps the stored DEST byte through 0x40213b64: stored 33..42 -> live 25..34, covering live 0..68 [D]; so module knobs round-trip by position (the inverse on save 0x400dc6a0 not re-read [O]). Position is shared by all machines: after a machine change the LFO keeps moving that index (finding 180); the list/name then comes from the new type's code. Module missing: tick still moves the live word; name lookup returns stock/0 [O]. DN2/ST mapping not read [O].

4. If the bit is set: name/group come from our row words 10/12/0 (fine). P-lock is a different gate (class bit, finding 64), unchanged. LFO ignores the module range: tick clamps to 0..0x7f00 only, so narrow ranges (slot 0..15) need DSP-side clamps (SHOT does). On/off knob: LFO makes it flip. A slot knob becomes a destination (stock Sample Slot 0xcd = 0 is not).

5. History. Before 7549a4f5c7 (2026-11-02) every DT2 module knob used 0xd1 (works). That commit made default glyph = 0xcc, since then default-glyph knobs are not destinations. #1414 (d82d755d4e) touched no devices/, services/rows or machines files; services/lfo does not hook the list. #1058 (closed, base fa513a2c1) fixed it with constant 0x1e00 in recipe word 9 (spec 0x109, LFO_DEST_ALL in services/rows/src/lib.rs), finding 162-lfo-destination-mask.md on that branch. Not on main.

6. Smallest fix. Not in services/machines/src/build. In services/rows/src/lib.rs lower_param_row: vals[10] = 0x1e00 and set recipe word 9 to 0x10a in devices/digitakt-ii.toml (not 0x109: it is the framed index now); DN2 needs it too (onoff) and ST ok. Smaller alternative: DT2/DN2 `encoder` template -> 0xd1/keep, but that changes w8 and the glyph; do not. Per-role choice (slot/onoff excluded) would need the role in the row, i.e. build/lower.rs; avoid unless wanted.

**[O]** Emulator check, not run: dk:dev on DT2 with a default-glyph module machine, open MOD page, LFO1 DEST list: read list entries, then set row 0x10a and compare; also set DEST to a module knob, save kit, reload, read DEST byte and list.

Lead: issue #1464 (outside report); its cause for the Digitakt II holds against the image bytes **[D]**.

## Later (2026-12-24)

- It is a regression: `7549a4f5c7` (#284) gave the default glyph the template `0xcc` on DT2, and the on/off knob `0xdd` on DN2; both have 0 in the word.
- **[C]** The fix does not belong in `lower_param_row` or the recipe: effect rows and send rows are built through the same function (`services/rows/src/lib.rs`), so they would change too, and the recipe is in the flashed image. The machine's own call (`services/machines/src/apply.rs:148`) sets the word after the row is built; only `machines` changes.
- **[O]** Finding 200 and the reading behind issue #1464 disagree on which of the row words +0x18 and +0x1c is the CC and which the NRPN number. To be traced before module knobs get MIDI numbers (plan 6b).
- A SHOT device test took the refusal of START, END, PLAY and SMP as LFO destinations on DT2 for stock behaviour (`f5bfd83bc5`, `22cbd6fc36`); it is very likely this fault. The fix enables that case again.
- Seen after the fix: in the emulator on the Digitakt II, with the `pluck` machine, the LFO DEST list offers its knobs (**[D]**, once). SHOT's START on the Digitakt II is accepted after the fix: `wave-fine-words.device.test.ts` (case `lfo`, dt2 and dn2) passed on a fresh run (**[D]**, once); END, PLAY and SMP were not run **[O]**. The on/off knob of the demo machine on the Digitone II was NOT accepted in the same run (`demo-machine` dn2: the DEST word stayed 0): open **[O]**, cause not found. Explains [225](225-dt2-lfo-dest-start.md).
