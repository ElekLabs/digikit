# SHOT: loop start and crossfade

Status: agreed with Em 2026-12-30, built; proven on the emulator, not measured on hardware yet. Facts from the probes on lane shot-xfade (emulator) and lane fine-reader; the look is decided (lane xfade-look, `look3.html`).

**What the user gets.** START: where the sample begins. LOOP: where the loop begins, 0 or before START means at START. XFD: the length of the fade, 0 to 127 = half of the loop. END: the end of the sample and of the loop. Knobs E, F, G, H on both pages; the zoom of the wave page moves to C.

**Where the values live**

| | LOOP | XFD | Needs a flash |
| --- | --- | --- | --- |
| Digitakt II | word 29, native | word 30, native | no ([finding 253](../findings/253-words-29-30-as-track-values.md)) |
| Digitone II | native, a free position | native, a free position | no |
| Syntakt | knob position 6, native | knob position 7, native | no |

Native: saved with the sound, locks, LFO, live recording, copy and paste, by the firmware itself. Words 29 and 30 become a general offer of the machines service on the Digitakt II, for every machine that plays no stock sample.

**Old patterns play exactly as today.** On the Digitone II and the Syntakt the new places can hold what another machine left there, and nothing in the value tells. So the meaning is tied to PLAY: the two loop modes of today keep their numbers and ignore LOOP and XFD. Two new loop modes behind the last one use them. The screen shows one name for both. The knob of PLAY offers the new ones only (REV, REV.L, FWD.L, FWD, each once). The first turn of LOOP or XFD on an old loop switches PLAY to the new one and gives both their defaults first, then turns as always: a held trig locks the turned value, the switch goes into the sound. No second machine, no conversion of projects, the same on all three devices.

**Moved while a note plays** (agreed 2027-01-01, no click). In a loop, moved START, LOOP, END and XFD count from the next pass. In a one-shot START counts from the next note. END moved to or behind the read position ends the note with a fade of about 3 ms. A change of PLAY reaches the new reading by the same fade, on every device and also between an old loop and the new one of the same direction. While a fade of a loop runs, markers that move are read when it has ended, so that nothing moves the read position a second time. With the knobs at rest the output is as before.

**Cost of a turn** (SHARC, instructions for one voice in a block, measured on the rig). During the fade both readings are read the direct way, and the fine reading takes its history in the block after it. The dearest block of a turn is under 9,500, except in a loop of a few hundred frames with XFD near full: 11,136 was the figure accepted, and a search over more lengths and pitches finds 11,553 (Digitakt II) and 11,701 (Digitone II) at a loop of 230 frames, in the fade after a turn or after a loop left its pass. That is above the 10,725 at which SHOT fits on all 16 tracks of the Digitakt II. Accepted (at 11,136): a block with a note start in the same case costs 12,408 (12,224 before this change), which is a question of its own.

**Stored values.** 0 REV, 1 and 2 the loops of older sounds, 3 FWD, 4 and 5 FWD too, 6 REV.L and 7 FWD.L with LOOP and XFD.

**The limit of the old-pattern promise, for an LFO, a CC or a lock that moves PLAY of an older sound.** On main PLAY ended at FWD (3): every higher value played FWD. Now the same holds up to a moved value below 6.0, so two units above FWD. A moved value of 6.0 or more plays a new loop (6 REV.L, 7 and above FWD.L) with whatever LOOP and XFD hold: on an old FWD sound that is a movement of 3 or more units up, on REV.L 5 or more, on REV 6 or more. Movements down are as on main.

**A new loop moved down** (from 7): 6 is REV.L, then 5, 4 and 3 all play FWD (one shot), then 2 and 1 the loops of older sounds (START to END, no LOOP, no XFD), then REV. PLAY is read in every block, so a note changes with it. Nothing there is silent or stuck; the old loops under an LFO sound different from the new ones only in ignoring LOOP and XFD.

**Retired options** are a general declaration (`DK_OFFERED`, `DK_RETIRED` and `depends` of `dk_parameter_def`), carried out by the machines service: the next machine that gets new parameters declares the same. Known and accepted: until the first turn LOOP and XFD show what lies in their words (0 on the Digitakt II, possibly an old value on the other two); a value that comes past the service (a CC, the Workbench) does not leave a retired option; a p-lock of PLAY itself steps the stored values.

Left over: a track that was not a loop (REV or FWD) and is turned to a loop can show a LOOP value that another machine left (Digitone II, Syntakt). It is seen on the wave at once and nothing old changes its sound.

Back to a stock sample machine on the Digitakt II: step locks on LOOP and XFD stay in the pattern and change nothing. An LFO aimed at LOOP or XFD keeps its aim, shown as SRC SLOT, as stock keeps every aim by position when the machine of a track changes.

**Rejected.** A second machine id for the new SHOT: exact, but it takes one of 8 machine numbers, has to be hidden from the list, and moving a track over resets its knobs. Fixing the values when a project loads: the project file does not say which version of SHOT saved it, and it misses kits and presets on the +Drive.

**Parts**

| Owner | What |
| --- | --- |
| the piece of a loop, `<dk/sample/...>` | START, LOOP, END, direction and amount give the frames of the loop and of the fade; one rule for the page and both voices, one table of cases |
| the fade, `sdk/dsp/sample` and the peer's C | reads the second place and mixes; knows no SHOT |
| the markers in force, `<dk/peer/loop_markers_in_force.h>` and `sdk/dsp/sample/loop_markers.inc` | which first frame and end a loop plays while markers move under a note; one table of cases for both processors |
| the short fades, `shot/src/voice/shot_fade.h` | a turn of PLAY fades the old reading out under the new one; a one-shot that END ends reads on as it falls silent |
| the fade in force, `<dk/peer/loop_in_force.h>` and `sdk/dsp/sample/loop_fade.inc` | which fade a block plays while LOOP, XFD or the direction change under a note; one table of cases for both processors |
| waveform component | three markers, hatched pieces |
| machines service | places 29 and 30 on the Digitakt II |
| SHOT | the knobs, PLAY, the switch from an old loop |
