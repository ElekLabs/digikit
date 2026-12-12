# Stock sequencer inventory: Digitakt II, Digitone II, Syntakt

Read-only research. All facts are marked **[D]** (read once from the manual text, not checked by a second reader). Nothing here is marked [V].

## Sources and conventions

Official manuals (PDF, read as text with pdftotext):

- **DT2** = Digitakt II User Manual, OS 1.17, last updated 2026-09-24 (`https://www.elektron.se/media/2026/10/Digitakt-2-User-Manual_ENG_OS1.17_260930.pdf`).
- **DN2** = Digitone II User Manual, OS 1.12, last updated 2026-11-25 (`https://www.elektron.se/media/2026/11/Digitone-2-User-Manual_ENG_OS1.12_261125.pdf`).
- **ST** = Syntakt User Manual, OS 1.42, last updated 2026-09-24 (`https://www.elektron.se/media/2026/10/Syntakt-User-Manual_ENG_OS1.42_260930.pdf`).
- **RN** = official OS release notes on elektron.se: `/release-notes/digitakt-ii-os-release-notes`, `/release-notes/digitone-ii`, `/release-notes/syntakt-os-release-notes`.

Page numbers are the manuals' own printed pages; "§" is the section number in that manual. The PDFs were found through the elektron.se support-downloads pages.

Pointer only (not used as a source for any claim): knobwerk.com is an unofficial HTML rebuild of these manuals. I used it for section navigation and for its parameter API, which showed PROB as 0–100 % default 100 for DN2 and ST. I read the official PDFs for everything cited.

"nf" means **not found** in that manual or its release notes. It does not mean absent.

Limits of the text extraction: the negation glyph (a bar or "not" sign) is dropped from the PDF text. The DT2 and ST lists therefore read "PRE is true when PRE is false". The DN2 text keeps the words "(Not PRE)", "(Not NEI)", "(Not 1ST)", "(Not LST)", "(Not A:B)", so each condition has a negated twin. Maximum values of A:B, PL1/PL2, retrig count and similar are not printed in any of the three manuals.

Device shape, for context: DT2 and DN2 have 16 tracks, each audio or MIDI (DT2 §5.3.2, DN2 §5.3). ST has 12 audio tracks (1–8 digital, 9–12 analog) and an FX track, 13 sequencer tracks (ST §7.10); MIDI tracks come from assigning a MIDI machine.

---

## 1. Trig conditions and probability

| Feature | DT2 (1.17) | DN2 (1.12) | ST (1.42) | Source |
|---|---|---|---|---|
| Condition list (COND, knob H on DT2/DN2, knob D on ST) | PRE, not-PRE, NEI, not-NEI, 1ST, not-1ST, LST, not-LST, A:B, not-A:B. FILL is a separate parameter on TRIG PAGE 1 (ON or OFF), not part of COND. [D] | Same ten as DT2, written "(Not X)" in the text. FILL is separate (ON/OFF). [D] | COND list: X% (probability), FILL, not-FILL, PRE, not-PRE, NEI, not-NEI, 1ST, not-1ST, LST, not-LST, A:B, not-A:B. FILL is inside the COND list. [D] | DT2 §10.7.3 (printed in the 10.8 block) p48, §11.2 p53–54. DN2 §10.12.3 p51, §11.2 p57–58. ST §9.10.3 p44–45, §10.2 p50–51 |
| LST, not-LST, not-A:B added on ST in OS 1.40 | n/a | n/a | RN "1.30B to 1.40": "Added new trig conditions: LST, Not LST, Not A:B". [D] | ST RN |
| A:B range | Maximum for A and B: nf. Examples in the text go to 4:7. [D] | nf (same examples) | nf (same examples) | DT2 p48, DN2 p51, ST p45 |
| A:B counts what | Passes of the pattern, or of the track if the track length is shorter than the pattern. [D] | Same | Same | as above |
| 1ST / LST meaning | 1ST: first play of the pattern when looped. LST: last play before changing to another pattern. [D] | Same | Same | as above |
| PRE / NEI meaning | PRE: the most recently evaluated condition on the same track was true. NEI: the same for the neighbor track, defined as the track before the active one (track 3 for track 4). NEI is false if the neighbor has no conditional trigs. PRE/NEI trigs are not themselves evaluated as sources. [D] | Same | Same | as above |
| Probability parameter (PROB) | Own parameter on TRIG PAGE 1, default 100 %, re-evaluated every time a trig is set to play, can be parameter-locked. Range and step: nf in the manual text. [D] | Same wording. Range in the text: nf. (Pointer: unofficial API gives 0–100 %.) [D] | 0 %–100 %, default 100 %, step nf. COND temporarily replaces PROB in the UI, and a placed condition overrides PROB (example: PROB 70 % plus FILL means the trig plays only and always in FILL mode). [D] | DT2 §11.2 p53; DN2 §11.2 p57; ST §10.2.4 p50–51 |
| Probability on MIDI tracks | The PROB text in the DT2 section covers trigs generally; MIDI trig page not read in detail. [D] | PROB track types audio and MIDI (pointer) | MIDI tracks have PROB (ST §11.2.5) and the FX track has it too (§12.2) | ST §11.2.5 p59 |
| Condition lock mechanism | Hold a placed trig, turn knob H. Note trig or lock trig. Conditions are "conditional locks". [D] | Same | Same, knob D | as above |

## 2. Euclidean mode

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Scope | Per track. Menu `FUNC+AMP`. [D] | Per track. Menu `FUNC+AMP`. [D] | Per track. Menu: TRIG PARAMETERS pressed twice (it is TRIG PAGE 2). [D] | DT2 §10.3 p44–45; DN2 §10.6 p46–47; ST §9.4 p39–40, §10.3 |
| Generators | Two pulse generators, PL1 and PL2 (number of pulses). Maximum pulses: nf. [D] | Same | Same | as above |
| Rotation | R01, R02 per generator, TRO for both. Range nf. [D] | Same | Same | as above |
| Boolean operator OP | OR, XOR, AND, SUB (SUB = generator 1 minus generator 2). [D] | Same | Same | as above |
| Length | LEN (track length) is shown in the menu, only in PER TRACK mode. The Euclid step count is the track length. [D] | Same | Same | as above |
| Interaction with normal trigs | Hand-placed trigs are hidden and inactive while EUC is on and return when it is off. Manual trig placement is not possible in Euclid mode, but parameter locks on generated trigs are. `FUNC` held while turning EUC off converts the pattern to regular trigs and removes the earlier hand-placed trigs. Pressing an already-generated trig keeps it in regular mode after EUC is switched off. [D] | Same | Same (the DT2-style text "if you place trigs in normal mode, they will be distributed according to settings" appears on DT2 only) | as above |
| Euclid parameters addressable by MIDI CC/NRPN | Yes (appendix B.6: PL1, PL2, EUC on/off, R01, R02, TRO, OP) [D] | Yes (appendix C.6) | Yes (appendix B) | DT2 App. B.6 p110 |
| Euclid parameters as LFO destinations | Not in the destination list [D] | Not in the list [D] | Not in the list [D] | DT2 App. C p114–115; DN2 App. D p118–119; ST App. C p119–121 |
| Euclid trigs combined with conditions/probability | Euclid trigs carry the normal TRIG parameters. Whether PROB/COND can be locked on generated trigs: nf. | nf | nf | none |

## 3. Randomise

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Parameter-page randomise | `[PARAMETER]+YES` randomises the relevant parameters of that page on an audio track; each press randomises anew. One action, not a live process. `+NO` restores the last saved state. [D] | Same wording. [D] | Same. "The TRIG [PARAMETER] page can not be randomized." [D] | DT2 §11.1; DN2 §11.1; ST §10.1 p50 |
| Randomise trigs, notes, velocity or conditions | nf | nf | nf | none |
| Random slice allocation | `CREATE RANDOM LOCKS` (GRID and SLICE machines): applies slices randomly as SLICE locks onto already-placed note trigs. A one-shot action, re-randomises on each press. [D] | n/a (no sample machines) | nf | DT2 §A.2 (GRID machine, ALLOCATE SLICE menu; also slice menu in §11.4) |
| Live probabilistic randomness | Only PROB and the A:B/PRE/NEI/FILL conditions, evaluated live at each trig (see section 1). LFO RND waveform exists as a modulator (section 6). [D] | Same | Same | as above |

## 4. Pattern and track length

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Steps per pattern | Up to 128 steps over 8 pages of 16. [D] | Same (128, 8 pages) | Up to 64: LENGTH shown against a total; TRACK LENGTH shortcut `FUNC+UP/DOWN` steps "2/16 to 64/64"; page keys `TRIG 9–12` select pages 1–4. The manual text has no sentence "up to 64 steps". [D] | DT2 §10.7 p45–47; DN2 §10.11 p48–50; ST §9.9 p42–43, §9.3.2 |
| Per-track length | PER TRACK mode (`FUNC+YES` toggles with PER PATTERN). Track length and SPEED per track. Shortcut `FUNC+UP/DOWN` for track length "2/16 to 128/128". [D] | Same | Same, but the menu is called SCALE and the speed control SCALE; track length "2/16 to 64/64" | as above |
| Per-track speed (polymeter by speed) | SPEED 1/8X, 1/4X, 1/2X, 3/4X, 1X, 3/2X, 2X (seven values) [D] | Same | Same, parameter named SCALE [D] | as above |
| Master length | PATTERN column: RESET (pattern reset: steps before all tracks restart; INF = never restart) and CHANGE (how long the pattern plays before a cued or chained pattern starts; OFF = at end of pattern; CHANGE overrides RESET if smaller). Numeric ranges of RESET/CHANGE: nf, only "INF" and "OFF" are named. [D] | Same | M.LEN (master length, INF allowed) and CH.LEN (change length) [D] | DT2 p46–47; DN2 p49–50; ST p43 |
| Longest cycle before the pattern repeats | Not stated in the manual. Derived, not from the manual: with no master reset, tracks of different length and speed loop independently, so the cycle is set by the tracks' own lengths and speeds (for example 128 steps at 1/8X is 1024 steps of the 1X grid). With RESET or M.LEN set, all tracks restart at that step count. Per song row, ROW LENGTH is 2–1024 steps. [D] | Same | Same (64-step tracks) | as above; song row length DT2 §10.9.1 p50 |
| Pattern-page loop (play chosen pages only) | Yes: GRID RECORDING, hold `PAGE`, press `TRIG 9–16` to loop selected pages; `PAGE+NO` resumes. [D] | nf in the text read (DN2 sections follow the same recording-mode text; not separately confirmed) | Yes, `TRIG 9–12` (pages 1–4) [D] | DT2 §10.2.2 p42; ST §9.3.2 p38 |
| Page autocopy when extending length | Yes (PERSONALIZE > PAGE AUTOCOPY) [D] | Yes (PERSONALIZE > AUTO COPY) [D] | Yes (RN 1.40: PERSONALIZE option) | DT2 §14.7.5 p82; DN2 §10.11.1 p48; ST RN |
| Pattern tempo | Global or per-pattern tempo; swing per pattern | Same | Same (`FUNC+YES` switches GLOBAL/PATTERN) | DT2 §7.3.1; ST §9.1 p36 |

## 5. Song mode and chains

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Songs | 16 songs per project, each up to 99 rows. [D] | Same | Same | DT2 §10.9 p50–52; DN2 §10.13 p53–55; ST §9.12 p47–50 |
| Row fields | LABEL, PTN, ROW PLAY COUNT (range nf), ROW LENGTH 2–1024 steps (last 25 values K00–K24), ROW TEMPO (per row, or one song BPM; swing always per row), ROW MUTE (track mutes per row). END row: LOOP or STOP. [D] | Same | Same | as above |
| Row operations | Insert, copy, paste, delete, reset to pattern defaults; create rows from a chain; loop current row; jump to a row. [D] | Same | Same | as above |
| Chains | One chain at a time, any patterns in banks A–H, up to 64 patterns; looped when finished; not saved and lost on power-off. Can be built while running. [D] | Same | Same ("can be to 64 patterns long") | DT2 §10.1.3 p40–41; DN2 §10.1.3; ST §9.11 p46–47 |
| Pattern queue by MIDI | Program change selects and queues patterns when PRG CH RECEIVE is on. [D] | Same | Program change 0–127 selects pattern 1–128 | DT2 §14.4.1; ST §7.12 p27 |

## 6. LFOs

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Count | 3 LFOs per audio track, 2 per MIDI track [D] | 3 per audio track, 2 per MIDI track [D] | 2 per audio track (LFO page 1 and 2); 1 LFO page on a MIDI track; 2 LFO pages on the FX track [D] | DT2 §11.9–11.11 p58–61; DN2 §11.9 p63; ST §10.9–10.10, §11.6, §12.8–12.9 |
| Parameters | SPD (bipolar, negative runs backward), MULT, FADE (−64–63), DEST, WAVE, SPH (SLEW when WAVE = RND), MODE, DEP (bipolar). [D] | Same | Same [D] | as above |
| Waveforms | TRI, SIN, SQR, SAW, EXP, RMP, RND (bipolar: TRI, SIN, SQR, SAW, RND; unipolar: EXP, RMP) [D] | Same | Same | as above |
| Trig modes | FRE, TRG, HLD, ONE, HLF [D] | FREE, TRIG, HOLD, ONE, HALF [D] | FRE, TRG, HLD, ONE, HLF [D] | as above |
| Slowest speed (longest period) | Table (steps per full cycle): SPD 1 with MULT 1 = 2048 steps, which is 128 bars of 16 steps in 4/4 at 1X. Table rows start at SPD 1; behaviour at SPD 0 is nf. [D] | Table identical to DT2 (2048 steps) [D] | Table in whole notes: SPD 1, MULT 1 = 128 whole notes = 128 bars of 16 steps with SCALE 1X [D] | DT2 §11.11 p60; DN2 §11.11 (same table); ST §10.10 p57 |
| Modulate trig-related values (VEL, NOTE, LEN, PROB, COND, micro-timing) | Not in the destination list [D] | Not in the list [D] | Not in the list [D] | DT2 App. C p114–115; DN2 App. D p118–119; ST App. C p119–121 |
| Destinations | Audio: LFO1 params (from LFO2/3), LFO2 params (from LFO3), SRC: Tune, Play Mode, Sample Slot, machine knobs E–G, Level; FILTER (all envelope and base/width/key-tracking items); AMP (envelope, pan, volume); FX sends, bit reduction, SRR, overdrive. MIDI: pitch bend, aftertouch, mod wheel, breath, CC1–16 values, LFO1 params (from LFO2). [D] | Audio: LFO params, SYN knobs A–H pages 1–4 (machine dependent), FILTER, AMP, FX as DT2. MIDI: pitch bend, aftertouch, mod wheel, breath, CC1–16, LFO1 params. [D] | Audio: LFO1 params (from LFO2), machine parameters 1–8, FILTER, AMP (envelope, delay and reverb sends, pan, volume, overdrive, envelope reset). MIDI: pitch bend, aftertouch, mod wheel, breath, CC1–8. FX track: delay, reverb, external-input items, filter. [D] | as above |
| Destinations that act on the sequencer | None listed. | None listed. | None listed. | as above |
| Per-trig LFO control | LFO.T on the TRIG page: whether the trig triggers the LFO (lockable) [D] | Same | Same (LFO.T). On the FX track, note trigs trigger LFOs and envelopes. [D] | DT2 §11.2; ST §9.3.1 p37 |

## 7. Parameter locks

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| What can be locked | Parameters on all PARAMETER pages for all track types (audio and MIDI), including TRIG-page items PROB, COND (as conditional lock), FILL, LFO.T, FLT.T, retrig RTRG/VFAD/LEN/RATE, portamento. Preset lock (preset from the pool per trig). The MIDI track CHAN parameter cannot be locked. [D] | Same; preset locks too [D] | Same; sound locks (sound from the pool of the same voice type) [D] | DT2 §10.8.1–10.8.2 p47–48; DN2 §10.12.1–10.12.2 p50–51; ST §9.10.1–9.10.2 p43–44 |
| Limit | Up to 80 different parameters locked per pattern (a parameter counts once regardless of how many trigs lock it) [D] | 80 | 72 | as above |
| Lock trigs (locks without a note) | Yes, `FUNC+TRIG`; lock trigs are yellow, note trigs red. [D] | Same | Same | as above |
| Condition locks | Yes (section 1) | Yes | Yes | as above |
| Micro-timing | Per step, stored in the pattern. Numeric range: nf. [D] | Per step; in the NOTE EDIT menu per note, TIME range −23 to 23 ("12 moves a note halfway towards the next trig") [D] | Per step, range nf [D] | DT2 §10.4 p45; DN2 §10.3.1 p43 and §10.8 p48; ST §9.5 p40 |
| Velocity and length locks | VEL and LEN on TRIG page, lockable; JUMP step-record mode locks LEN on each placed trig [D] | Same; per-note VEL/LEN/NOTE/TIME in NOTE EDIT [D] | Same; LEN can be infinite [D] | DT2 §11.2, §10.2.4; DN2 §10.3.1; ST §10.2 |
| Note locks | NOTE on TRIG page; `NOTE+press` selects scale-only values or chromatic depending on PERSONALIZE NOTE PARAM [D] | Same | Same (NOTE PARAM added in ST OS 1.40) | DT2 §14.7.6; ST RN 1.40 |
| Lock all trigs on a page or track | `TRIG+PAGE` or `TRIG+TRK` while turning a knob (added DT2 OS 1.10) [D] | Same (DN2 OS 1.10) | Same (ST OS 1.40) | DT2 §10.8.1 p48; RNs |
| Snap locks | nf for sequencer locks (snap values are in the MOD destination list only) | nf | `TRIG+FUNC` + knob locks to snap values (ST OS 1.40) [D] | ST §9.10.1 p43; RNs |
| Live-record lock options | PERSONALIZE LIVE REC OVERDUB; PARAM LIVE REC (locks on all steps or only steps with a trig) [D] | Same | Same (OS 1.40) | DT2 §14.7.7–14.7.8 |

## 8. Retrig, ratchets, micro-timing, swing

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Retrig parameters | RTRG on/off, VFAD (velocity fade) −64 to 64, LEN 0.125–INF (in steps, 1/16 = one step), RATE 1/1, 1/2, 1/3, 1/4, 1/5, 1/6, 1/8, 1/10, 1/12, 1/16, 1/20, 1/24, 1/32, 1/40, 1/48, 1/64, 1/80 (nominal 1/16 = one per step). Audio tracks only. [D] | Same set (RATE list given in the trig-mode section); VFAD −64–64; LEN 0.125–INF [D] | RETRIG on/off, RATE (same 17 values, default 1/32), LEN 0.125–INF, VEL −128 to 127 [D] | DT2 §11.3 p54–55, §8.5.4; DN2 §11.3 p58–59; ST §9.6 p40–41 |
| Retrig count limit | nf (rate and length define it) | nf | nf | none |
| Retrig per trig | Lockable per trig (RTRG lock) [D] | Same | Same | as above |
| Micro-timing | See section 7. Quick offset of all trigs: `TRIG+FUNC` then `LEFT/RIGHT`. [D] | Same | Same | as above |
| Swing | 51–80 %, default 50 %, per pattern (TEMPO menu, knob D); per song row [D] | 51–80 % [D] | 51–80 % (TEMPO menu, knob E) [D] | DT2 §7.3.1 p22; ST §9.10.5 p45 |
| Quantize | QUANTIZE menu: TRACK and PATTERN amounts (range nf) [D] | Same | TRK and GLOBAL, 0–127 [D] | DT2 §10.6 p45; ST §9.7 p41 |
| Track speed (rate change) | 1/8X–2X per track or pattern | Same | Same | section 4 |

## 9. Fill mode, mutes, performance tools

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Fill mode | `YES+PAGE` for one pattern cycle; hold `PAGE` for as long as held; latch with `PAGE+YES`. Drives FILL conditions. [D] | Same | Same | DT2 §10.8.4 p49; DN2 §10.12.4 p52; ST §9.10.4 p45 |
| Mutes | GLOBAL MUTE and PATTERN MUTE, prepared (queued) mutes, QUICK MUTE; per-song-row mute. ST text: mute mutes the trigs, not the audio. [D] | Same | Same; mute mode remembered across power cycles; 13 tracks including FX [D] | DT2 §8.5.3; DN2 §8.5.3; ST §7.10 p25–26 |
| Control All | Hold `TRK` and change a parameter: affects all audio tracks (configurable set in SETUP > KIT > CONTROL ALL CONFIG; MIDI tracks excluded). `NO` before release reverts. [D] | Same | Same; config menu added OS 1.40 [D] | DT2 §6.2.2 p19, §9.8.1; DN2 §9.6.1; ST §7.5.3 p23, §14.3.6 |
| Perform kit mode | `FUNC+PRESET/KIT`: preset parameter changes are not auto-saved and kits are not reloaded on pattern change; reload and save actions. [D] | Same | nf (no "perform kit" or similar in the text read) | DT2 §10.10 p52–53; DN2 §10.14 p55–57 |
| Temporary save / reload of the pattern | `FUNC+YES` save, `FUNC+NO` reload [D] | Same | Same | DT2 §10.8.6; DN2 §10.12.6; ST §9.10.7 |
| Trig modes (what the 16 trig keys play) | TRACKS, VELOCITIES (8–127 in steps of 8), RETRIGS (the 16 rates), SLICES, PRESET POOL; recordable live. [D] | TRACKS, VELOCITIES, RETRIGS, PRESET POOL (no SLICES) [D] | Instead: trig modifiers (RETRIG, VELOCITY, MOD A, MOD B; four values each; MOD A/B pick a destination parameter; recordable as locks) [D] | DT2 §8.5.4 p27–29; DN2 §8.5.4; ST §7.11 p26–27 |
| Scenes or per-track performance macros | nf | nf | nf | none |
| Track swap | SETUP > KIT > TRACK SWAP (settings, presets and sequencer data) [D] | Same (track layers swapped too) | nf | DT2 §9.8.1; DN2 RN 1.10A |
| Anything that changes many tracks at once | Control All, pattern transposes (DN2 only, section 11), global mute, perform kit, pattern speed | same | Control All, global mute, GLOBAL quantize | as above |

## 10. Arpeggiator

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Present | nf | Yes: ARPEGGIATOR menu, per track; settings are saved in the preset. Not on MIDI tracks. `FUNC+ARPEGGIATOR` toggles. [D] | nf | DN2 §9.7 p39–41 |
| Modes | n/a | OFF, TRUE (as inserted), UP, DOWN, CYCL (up then down) [D] | n/a | DN2 §9.7.1 |
| Speed / range / length | n/a | SPEED synced to BPM (value list not printed in the text read; options were extended in OS 1.10 per RN). RANGE sets octaves, then resets. N.LEN note length. LEN up to 16 sequencer steps. [D] | n/a | DN2 §9.7.2–9.7.5; DN2 RN 1.10 |
| Pattern editing | n/a | OFS per arp step in semitones, steps mutable, pattern rotation with `FUNC+LEFT/RIGHT` (OS 1.10), copy/paste/clear [D] | n/a | DN2 §9.7.6 |
| Lockable per trig | n/a | nf (arp settings are part of the preset; lock behaviour not stated) | n/a | none |

## 11. Note and pitch tools

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Scale and root | KB SCALE (appendix D list), ROOT NOTE, KB FOLD on/off. Stored in the pattern. [D] | SCALE, ROOT, MODE: NORMAL, FOLDED, CHORD ROOT, CHORD CENTER, CHORD SPREAD, CHORD MEMORY. SCALE/ROOT/MODE per track or per pattern (CONFIG, OS 1.10). [D] | KB SCALE (appendix E), ROOT NOTE, KB FOLD; stored in pattern [D] | DT2 §8.5.2 p26; DN2 §8.5.2 p25–26; ST §7.9.1 p24–25 |
| Chord input | No chord keyboard. MIDI tracks: NOT1–NOT4, up to four notes per trig (recorded chord from external keyboard on MIDI tracks too). [D] | Chord modes (note input), TYPE/SHAPE (maj, min, 7th etc., or diatonic shapes 1-3-5, 1-3-5-7), BASS OCT, CHORD MEMORY LEARN (up to 16 chords per pattern). Chords affect how notes are added in LIVE and STEP recording and NOTE EDIT. Per-step multi-note via NOTE EDIT (per-note NOTE, TIME, LEN, VEL). [D] | MIDI tracks: NOT1–NOT4. SY CHORD machine: TYPE selects unison x2–x4 or chord (minor, Major, sus2, sus4 and others, appendix D), a voice setting, not a sequencer tool. [D] | DT2 §A.2.7, §10.2.2 p41; DN2 §8.5.2, §10.3.1; ST §11.2.2, App. D |
| Transpose (non-destructive) | nf (only keyboard octave shift and the preset OCTAVE setting) | Track transpose (`FUNC+[+]/[-]` semitones, `TRK+FUNC+[+]/[-]` octaves); pattern transpose (`PTN+[+]/[-]`); selectable track set (PATTERN TRANSPOSE CONF). Non-destructive: trig NOTE values do not change. Per-trig transpose (`TRIG+[+]/[-]`) in GRID mode. Page transpose (`TRIG+PAGE+[+]/[-]`) appears in RN 1.10 only. [D] | nf | DN2 §10.12.7–10.12.9 p53, §10.2.2; DN2 RN 1.10 |
| Note step control | PERSONALIZE NOTE PARAM: knob steps chromatic or in scale (press inverts) [D] | Same | Same (OS 1.40) | DT2 §14.7.6 |
| Keyboard follow / key tracking | KEY TRACKING: up to four parameters modulated by note (trig NOTE and incoming MIDI); VELOCITY MOD: up to four parameters by velocity; also aftertouch, pitch bend, mod wheel, breath. In SETUP > TRACK. [D] | Same family in the SETUP menu [D] | KEY TRACKING (OS 1.40), VELOCITY MOD present in the sound setup [D] | DT2 §9.8.2 p38–40; DN2 §9.6.2; ST RN 1.40 |
| External keyboard | Plays the active track chromatically on the AUTO channel; slices from C1 upward in SLICE=NOTE mode [D] | Same | Same | DT2 §8.5.2; ST §7.9.1 |

## 12. Cross-track behaviour

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| NEI / PRE conditions | NEI reads the track before the active track (track N−1) only; PRE reads the same track. [D] | Same | Same | section 1 |
| Track layering | nf | SETUP > KIT > TRACK LAYERING: a track's trigs also trigger other tracks with the same note; not cascading (track 3 is not triggered if 2 is layered to 1 and 3 to 2). [D] | PATTERN menu > TRACK RELATIONS (OS 1.40): layering, same non-cascading rule [D] | DN2 §9.6.1; ST §14.3.7 |
| Choke | nf | A track's trigs choke chosen tracks (note-off with a very short release) [D] | Same [D] | as above |
| MIDI tracks | Any of the 16 tracks can be a MIDI track (MIDI machine). They have locks, LFOs (2), micro-timing, per-track length, copy/paste; no retrig; Control All excluded. NOT1–NOT4 chord notes. [D] | Same | Tracks with a MIDI machine; 1 LFO page; CC1–8 value destinations [D] | DT2 §5.3.2 p14–16; ST §11 |
| Trig-to-trig modulation | Only the condition chain (PRE/NEI/FILL) and A:B counters. No value passing from one trig to another. [D] | Same | Same | sections 1, 6 |
| FX track | n/a | n/a | FX track note trigs trigger its LFOs and envelopes; it has PROB, conditions, locks | ST §9.3.1, §12 |

## 13. External input and clock

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| MIDI notes trig steps or tracks | Notes 0–15 (C0–D#1) trig tracks 1–16 regardless of the active track; other notes play the active track chromatically; MIDI recording goes to the active track on the AUTO channel (including 4-note chords on MIDI tracks). [D] | Same (notes 0–15) | Notes 0–11 (C0–B0) trig tracks 1–12; notes 12–84 play the active track in 73 variations [D] | DT2 §8.4; DN2 §8.4 p23; ST §7.12 p27 |
| Gate or trigger steps from incoming MIDI or audio | nf | nf | nf | none |
| Sidechain | Compressor with sidechain source (track, MAIN, comp mix, IN L/R). Audio effect only; it does not gate sequencer steps. [D] | Same | nf in the text read | DT2 §12.5; DN2 §12.5 |
| Input follower / audio-to-trig | nf | nf | nf | none |
| MIDI clock and transport | CLOCK RECEIVE and SEND, TRANSPORT RECEIVE and SEND, PRG CH RECEIVE/SEND; DIN 24/48 sync pulses on OUT/THRU. Details of stopped-sequencer or clock-loss behaviour: nf. [D] | Same | CLOCK RECEIVE/SEND, TRANSPORT RECEIVE/SEND [D] | DT2 §14.4.1–14.4.2 p77–78; ST §14.4.1 |
| Tap tempo by MIDI | C0 on the FX CONTROL channel (DT2 manual); `G10` on the FX CONTROL channel (RN 1.10 wording). Which is current: unresolved. [D] | RN 1.10: G10 on FX CONTROL | nf | DT2 §7.3.1; DT2 RN 1.10 |
| Trig keys and mutes send MIDI | TRIG KEY DEST and MUTE DEST: INT, INT+EXT, EXT [D] | Same | nf in the text read | DT2 §14.4.2 p78 |

## 14. Other sequencer-related items the headings miss

| Feature | DT2 | DN2 | ST | Source |
|---|---|---|---|---|
| Recording modes | GRID, LIVE (optional auto-quantize, overdub option), STEP (STANDARD and JUMP) [D] | Same, plus NOTE EDIT | Same as DT2 | DT2 §10.2 p41–44; DN2 §10.2–10.5; ST §9.3 |
| Trig shift | `FUNC+LEFT/RIGHT` in GRID mode shifts all trigs of the track [D] | Same | Same | DT2 §10.2.2 |
| Trig preview and save sound | `TRIG+YES` preview with locks; `TRIG+PRESET/KIT` saves the trig as a preset [D] | Same | `TRIG+SONG MODE` saves a sound | DT2 §10.2.2; ST §9.3.2 |
| Copy / paste / clear | Pattern, track, track page, parameter page, trigs with locks, song rows; undo by repeating the key press [D] | Same | Same (no parameter-page copy listed in the section read) | DT2 §10.8.5; DN2 §10.12.5; ST §9.10.6 |
| Portamento per trig | PORT and PTIM on TRIG PAGE 2, lockable; audio tracks only [D] | Same | PTIM/PORT on TRIG page 1 [D] | DT2 §11.3; ST §10.2.7 |
| Filter envelope and LFO trig enable per trig | FLT.T, LFO.T [D] | Same | Same | as above |
| Accent, slides (beyond portamento) | nf | nf | nf | none |
| Per-step conditional probability stacking | PROB and COND are separate parameters on DT2 and DN2; on ST, a placed condition overrides PROB. [D] | Same as DT2 | Same as stated | sections 1, 7 |
| "1:1 everything" style shortcuts | nf | nf | nf | none |
| Euclid parameters via MIDI | Yes (section 2) | Yes | Yes | section 2 |
| Slice and sample sequencing | SLICE parameter locks, linear and random slice allocation, Slice machine (OS 1.15) | n/a | SP TWINSHOT machine (OS 1.40) | DT2 RN 1.15; ST RN 1.40 |
| Release-note changes after the manual text | DT2 1.15 to 1.17: Slice machine, Outbox 8 only; no sequencer changes after 1.10 | DN2 1.11, 1.12: Outbox 8 only | ST 1.41, 1.42: Outbox 8 only | RNs |

---

## Gaps (strictly from the tables; no proposals)

Gaps that rest only on "nf" rows are marked **uncertain**.

1. **No LFO or modulator can act on trig-level values or the sequencer.** Every LFO destination list (DT2 App. C, DN2 App. D, ST App. C) contains sound, effect, and MIDI-output parameters, with no velocity, note, length, probability, condition, micro-timing or Euclid parameter. Rows: 2 (Euclid not a destination), 6 (destinations), 7.
2. **No randomisation of trigs, notes, velocities, conditions or lock values.** Randomise covers parameter pages (excluding the ST TRIG page) and DT2 random slice locks only, each as a one-shot action. Rows: 3, 7. **Uncertain**: rests on "nf" for any trig-level randomise.
3. **Cross-track conditions reach only the track immediately before.** NEI cannot name another track or read a counter. PRE reads the same track. A:B counts only pattern or track passes. There is no state that passes between arbitrary tracks. Rows: 1, 12.
4. **No arpeggiator on DT2 or ST. DN2's arpeggiator is per preset, at most 16 steps, and not stated to be lockable.** Rows: 10. **Uncertain** for DT2/ST (nf) and for per-trig arp locks (nf).
5. **Chord or scale tools act at input time on DN2 and not at playback.** DN2's chord modes and per-pattern scale shape what is entered. Row 11 shows no harmoniser that re-maps placed trigs at playback, and DT2 and ST have no transposition beyond keyboard octave. Non-destructive transpose exists only on DN2. **Uncertain** for DT2/ST transpose (nf).
6. **No external-signal-driven steps.** Incoming MIDI and audio can play notes or record, and the compressor sidechain acts on audio, but no input follower, threshold gate or audio-to-trig exists in the text read. Row 13. **Uncertain** (nf on all three).
7. **No scene or snapshot recall for tracks or patterns.** Perform kit mode (DT2, DN2) only keeps tweaked kits across pattern changes, and ST has none. Row 9. **Uncertain** (nf on scenes; nf on ST perform kit).
8. **Euclid is two generators plus one boolean operator per track, with no cross-track combination and no generator reading another track.** Row 2. The PL1/PL2/rotation maxima are nf, so any limit is uncertain.
9. **Conditions have no song-position or step-index term.** Available terms are pattern-pass counters (A:B, 1ST, LST), FILL, PRE, NEI and probability. Row 1. The A:B maximum is nf, so the largest cycle expressible is uncertain.
10. **Lock values are fixed per trig.** The tables show no per-lock probability, range, or step-wise lock sequence. Row 7. **Uncertain** (nf).
11. **Longest-cycle and RESET/CHANGE/M.LEN numeric ranges are not given.** The longest pattern repeat is only derivable (row 4), so any add-on that claims a longer polymeter cycle than stock needs the device checked.

## Where the sources were thin

- A:B maximum, PL1/PL2/rotation/quantize/micro-timing ranges and RESET/CHANGE numeric ranges are not printed in any manual.
- DN2 text for sections 8.4, 10.1 and DT2 §10.2.2 page-loop and some DN2 song/chain page numbers were taken by section, not re-read page by page.
- ST has no arpeggiator, transpose, perform kit or chord keyboard in the text read; "nf" there was checked by keyword search over the whole manual, not by reading every page.
- The negation glyph in PRE/NEI/1ST/LST/A:B and FILL is dropped by text extraction; confirmed as negations only from the DN2 "(Not X)" wording and the RN "Not LST, Not A:B".
