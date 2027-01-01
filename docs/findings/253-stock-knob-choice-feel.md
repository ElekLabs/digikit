# Which stock knob is a list: the feel of its encoder (DT2 1.17, DN2 1.12, ST 1.42)

Marks **[D]**: read once (static and from guest memory on the emulator, DSP `link`), not checked by a second reader against the image bytes.

## The fact

The record that the firmware builds at boot for each parameter code (`cf.param.fn.value_class`; DT2 `0x4293c040`, stride `0x44`; DN2 `0x4243425c`,
stride `0x44`; ST `0x41ba0a24`, stride `0x54`) holds at `+0x10` the config of the code's encoder filter (finding 201). Byte 0 of it is clear for a
config that holds after each step (classes D, E, F, X1, X3) and set for one that does not (A, B, C). On all three images the lists, pickers and on/off
cells have the first kind: LFO destination, waveform and trig mode of every LFO, filter type, play mode, sample slot and bank, the resets and routings.

One stock knob of two states turns as a smooth one: the Syntakt's Polarity (range `0..0x100`, its formatter prints `NEG` or `POS`). A range of at
most one unit is two states with nothing between them.

`services/device-knobs` (`choice.rs`): choice = stepped feel, or a range of at most `0x100`, or no config. `dk_param_info` then gives
`DK_PARAM_INFO_CHOICE`.

| Sound knobs | DT2 1.17 | DN2 1.12 | ST 1.42 (tracks 1 to 8) |
| --- | --- | --- | --- |
| choice | 54 | 35 | 38 |
| number | 73 | 138 | 320 |
| no config | 0 | 0 | 0 |

## What the feel does not say

The feel is how a knob turns, not what its value means. The value formatter does not separate the two either: a sample slot, an LFO destination
and an algorithm print digits.

- Stepped, but the values are ordered numbers, so MORPH switches them once instead of moving in a line **[O]**: DT2 Segment Size, Bars, Slice
  Select, Slice Length, Slice Grid; DN2 Main Octave, Algorithm; ST Fundamental Sub.
- Smooth with names as values, all of them ordered, so they move in a line: DN2 FM ratios (number tables), ST note lengths and speeds (`128T` to
  `25 S`), ST waveform morphs (`SINE`, `ASIN` with a percentage), ST chord balance (names at four places between numbers). DN2 Ratio B is an index
  into pairs of ratios (filter `p0 0, div 1`).

## What a move of MORPH does to the sequencer

Measured on the emulator, DSP `link`, 2027-01-02 **[D]**. Each window is 4.6 emulated seconds with a trig on every step of track 1: once without a turn, once with
MORPH turned without a pause, once with one snapshot of 48 knobs switched on and off. A and B hold 88 knobs on the Syntakt (tracks 1 to 8, nothing analog) and 96
on the Digitakt II and Digitone II.

**[C]** The earlier result that the Syntakt's steps came 4.8 % late was a fault of the emulator, not of MORPH. A busy main CPU skipped audio frames in `link` mode
([209](209-syntakt-link-mode.md), fixed in #1690). The same goes for the audio frame interrupt that seemed up to 1.8 frames late.

No note start moves. The block counter ran at 1500 a second in every window. The largest difference of the shortest and longest time between two steps against the
run without a turn, in instructions (one block is 88,000):

| | ST 1.42 | DT2 1.17 | DN2 1.12 |
| --- | --- | --- | --- |
| MORPH turned | 135 | 309 | 319 |
| a snapshot on and off | 1,236 (6.5 µs) | 64 | 64 |

A pass of `morph_pass` that moves every knob, in instructions from its entry to its return, interrupts included (on the Syntakt the audio tick is more than half):

| longest pass (mean) | ST 1.42 | DT2 1.17 | DN2 1.12 |
| --- | --- | --- | --- |
| before | 4.54 M (4.51 M) | 4.40 M (4.38 M) | 5.18 M (5.15 M) |
| after | 3.01 M (3.01 M) | 2.89 M (2.86 M) | 3.42 M (3.38 M) |

What made it cheaper: the stock rows are found once when `device-knobs` starts, and not by a search for their name at each lookup; its index holds the knob names; and
a pass walks A, B and the way back once together. What is left is mostly the firmware's own write of each knob, and the labels that are built for each read,
write and `dk_param_info`. A call that gives a row's number alone took the Syntakt to 2.5 M, but put 616 bytes into the system package, so it was not kept.
