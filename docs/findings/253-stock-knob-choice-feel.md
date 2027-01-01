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
