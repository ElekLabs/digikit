# 264: the order of a voice's chain: drive, reduction, filter, amp envelope (DT2 1.17, DN2 1.12)

Marks: **[D]** read once from the disassembly in the SHARC database, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: no second agent has checked the
image bytes. Static only: no emulator, no device. Reader: `[[topology.node]]` of the chain files.

## Order **[D]**

Both voice drivers (`FUN_1c642a` on DT2, `FUN_1c8ef1` on DN2, with their out-of-line parts) work on one buffer per voice, in this order:

| Step | DT2 call | DN2 call | Runs for a voice |
| --- | --- | --- | --- |
| bit reduction (finding 266) | `0x1c6b21` -> `0x1cdd8b` | `0x1c9459` -> `0xb8251b` | its amount is above 0 |
| saturator (overdrive) before the filter | `0x1c6c59` -> `0x1cb3d8` | `0x1c95c9` -> `0x1cdb56` | its routing word is 0 |
| first-order high-pass (DC filter) | no call | `0x1c94fd` -> `0xb80c39` | every voice |
| held sample (sample rate reduction) before | `0x1c6c44` -> `0x1cdecb` | `0x1c95b4` -> `0xb8265b` | its routing word is 0 |
| block biquad (base-width) before | `0x1c6c2f` -> `0x1ccbd8` | `0x1c959f` -> `0xb81368` | its routing word is 0 |
| filter, by type | table at `0x8055c874`, e.g. `0x1c6ead` -> `0x1cdbb2` | `0x1c98af` -> `0xb82342` and three more | its type is not 0 |
| saturator after | `0x1c7387` | `0x1c9935` | the word is 1 |
| held sample after | `0x1c7372` | `0x1c9b8f` | the word is 1 |
| block biquad after | `0x1c735d` | `0x1c9b7a` | the word is 1 |
| amp envelope (gain and segment player, 44-byte record) | `0x1c6f29` -> `0x1cbb57` | `0x1c99cc` -> `0xb80345` | every voice |

- The amp envelope runs after the filter on both devices. The record of 11 words is the amp record of finding 223.
- The machine's block is scaled by a gain before the overdrive (DN2 loop `0x1c9492`, x1.585 in finding 06; DT2 loop `0x1c6b46`). It is part of the machine step here.

## The DC filter of the Digitone II **[D]**

`0xb80c39` calls `0xb809f2` once per sample: `y = a*x + b*x_previous - c*y_previous`, in place on the voice buffer. The driver calls it for all 16
voices in every block (loop `0x1c94f7` to `0x1c9505`, no test), after the early overdrive and before the early sample rate reduction (finding 96).
The one writer of the coefficients that was found is the initialisation `0xb80b4b`, from 2 pi 5 and the sample rate: a high-pass at 5 Hz that
removes a constant offset (finding 16). So it changes the sound and it is a step of the path; it has no knob.

The Digitakt II has the same two functions (`0x1cc419` and `0x1cc204`, equal code), but its voice driver calls neither. Their callers are in the
effects and the dynamics.

## The routing knobs **[D]**

Each routing knob sets one gate byte per voice, and the gate picks the early or the late call. The word 0 (the knob's default) means before.

| Step | DT2: frame offset, read | DN2: frame offset, read |
| --- | --- | --- |
| SRR Routing | 308, `0x1c263a` (16-bit) | 358, `0x1c2b54` (16-bit) |
| OVR Routing | 312, upper half of the word at `0x1c2659` | 362, upper half of the word at `0x1c2bb6` |
| BW Routing | 274, `0x1c2759` | 324, `0x1c2b01` |

The frame offsets are those of the ColdFire parameter descriptors (`frame_params` of the SHARC database). The frame unpack (`FUN_1c24e9`, DT2;
`FUN_1c2712`, DN2) turns each word into "not zero": SRR and OVR as the two bytes of one 16-bit store (DT2 `0x1c2864`, DN2 `0x1c2c6a`), BW as a
byte (DT2 `0x1c2799`, DN2 `0x1c2b8d`). The driver copies the three bytes to its gate tables when a voice starts (DT2 from `0x1c6625`, DN2 from
`0x1c90fb`; DN2 tables `0x254aa4` SRR, `0x254ab4` OVR, `0x254ac4` BW). Finding 96 measured the DN2 BW gate from the panel, and finding 18 that
routing 1 changes the sound of overdrive and SRR on the Digitakt II.

- **[C]** Finding 06 ("Per-voice hook on DN2") and finding 53 call `0xb80c39` the amplitude envelope, before the filter. The envelope record (finding
  115) is played by `0xb80345`, after the filter.

## The amount of bit reduction **[D]**

The BR knob reaches the quantizer (`0x1cdd8b` DT2, `0xb8251b` DN2) of finding 266:

| Step | DT2 | DN2 |
| --- | --- | --- |
| frame word of the track (parameter BR) | offset 304, read at `0x1c2673` | offset 354, read at `0x1c2b9b` |
| times `0x38010204` (1/32512) into the track record | store at `0x1c281e`, record + `0x58` | store at `0x1c2be9`, record + `0x1b8` |
| the voice driver copies it into word 0 of the voice's control block | `0x1c6639` to `0x1c6642`, block `0x2459cc` | `0x1c910b` to `0x1c9114`, block `0x250020` |
| the quantizer runs when that word is above 0 | `0x1cddb1` | `0xb82541` |

Records: `0x2506ec`, `0xdc` bytes a track (DT2); `0x2554b8`, `0x234` bytes (DN2). Blocks: `0x14` bytes a voice.

