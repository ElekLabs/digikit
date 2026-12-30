# SHOT: loop start and crossfade

Status: agreed with Em 2026-12-30, being built. Facts from the probes on lane shot-xfade (emulator) and lane fine-reader; the look is decided (lane xfade-look, `look3.html`).

**What the user gets.** START: where the sample begins. LOOP: where the loop begins, 0 or before START means at START. XFD: the length of the fade, 0 to 127 = half of the loop. END: the end of the sample and of the loop. Knobs E, F, G, H on both pages; the zoom of the wave page moves to C.

**Where the values live**

| | LOOP | XFD | Needs a flash |
| --- | --- | --- | --- |
| Digitakt II | word 29, native | word 30, native | no [from the code; the gate as a card hook is not tried yet] |
| Digitone II | native, a free position | native, a free position | no |
| Syntakt | position 6, native | no way yet | LOOP no; XFD waits for the one flash |

Native: saved with the sound, locks, LFO, live recording, copy and paste, by the firmware itself. Words 29 and 30 become a general offer of the machines service on the Digitakt II, for every machine that plays no stock sample.

**Old patterns play exactly as today.** On the Digitone II and the Syntakt the new places can hold what another machine left there, and nothing in the value tells. So the meaning is tied to PLAY: the two loop modes of today keep their numbers and ignore LOOP and XFD. Two new loop modes behind the last one use them. The screen shows one name for both. Turning PLAY to a loop picks the new one; turning LOOP or XFD on an old loop switches PLAY to the new one and sets the other value to 0. No second machine, no conversion of projects, the same on all three devices.

Left over: a track that was not a loop and is turned to a loop can show a LOOP value that another machine left (Digitone II, Syntakt). It is seen on the wave at once and nothing old changes its sound.

Back to a stock sample machine on the Digitakt II: step locks on LOOP and XFD stay in the pattern and change nothing. An LFO aimed at LOOP or XFD keeps its aim, shown as SRC SLOT, as stock keeps every aim by position when the machine of a track changes.

**Rejected.** A second machine id for the new SHOT: exact, but it takes one of 8 machine numbers, has to be hidden from the list, and moving a track over resets its knobs. Fixing the values when a project loads: the project file does not say which version of SHOT saved it, and it misses kits and presets on the +Drive.

**Parts**

| Owner | What |
| --- | --- |
| the piece of a loop, `<dk/sample/...>` | START, LOOP, END, direction and amount give the frames of the loop and of the fade; one rule for the page and both voices, one table of cases |
| the fade, `sdk/dsp/sample` and the peer's C | reads the second place and mixes; knows no SHOT |
| waveform component | three markers, hatched pieces |
| machines service | places 29 and 30 on the Digitakt II |
| SHOT | the knobs, PLAY, the switch from an old loop |

**Order.** After the finer reader (lane fine-reader), on top of it: 1 places and knobs without sound, 2 loop start in all voices, 3 the fade, 4 the screens. Plots and sounds go to Em before the merge.
