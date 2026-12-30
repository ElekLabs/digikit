# Syntakt 1.42: what the peer voice of SHOT costs, and what the stock code does with the EMAC

Marks: **[D]** measured or read once, **[O]** open. Nothing is **[V]**. Instruction counts are of the emulator's ColdFire core; they are not cycles.

## The budget

- **[D]** The stock frame handler runs 86,217 instructions a frame with nothing playing; the core runs about 126,600 between two frames in the emulator's clock model ([finding 171](171-syntakt-peer-headroom.md)). That leaves about 40,000. A frame with a SHOT note playing measured 89,690 ([finding 197](197-syntakt-peer-voice-pre-amp.md)).
- **[D]** One SHOT voice with the flashed host's part was about 7,400 instructions a block and is about 3,970; eight voices went from about 59,000 to 32,000 (8 x one voice, not measured with eight).
- **[O]** The real clock of the peer is not known, so the free part is not known. `voice_budget = 8000` of `devices/syntakt.toml` is provisional.

## Instructions of one voice for one block of 32 frames

Method: the packed voice and the flashed voice host (`host_body.h`), compiled with the module flags, run on the `coldfire` crate alone (no firmware), one bound track,
a sample at its own pitch and 7 semitones up, forward, reverse and loop. **[D]**

| Part of the voice | before (C, `-Os`) | after (the SDK verbs) |
| --- | --- | --- |
| whole render call | 5,050 to 5,300 | 1,650 to 1,750 |
| read and interpolation | 1,460 | 630 (690 reverse; 1,360 when the block reaches an edge of a loop) |
| gain and float output | 2,700 (of it `float_bits` 1,400, the 32 x 32 product 990) | 795 |
| cursor rate | 630 (about 19 divides) | 80; 640 in the block where the pitch, PITCH or the sample rate changed |
| clear of the blocks | 190 | 0 |
| region and pool checks | 120 | 140 |

The flashed host adds 2,320 instructions a block for one voice, before and after. About 900 of them are the float round trip: `q31_of` 650, the level guard 220, the clear of the float block 60.

## What the stock code does (read, no code taken)

- **[D]** The stock sample reader (`FUN_40006764`) loads PCM16 sign-extended (`mvs.w`), interpolates linearly with a 12-bit fraction as two `mac.l` into one accumulator, takes it with `movclr`, and clears the rest of the block at the end of a sample.
- **[D]** The stages of the audio interrupt set `MACSR` to what they need (`0xa0`: fractions with saturation) and put `0x20` back; one stage saves and restores it. No stage saves an accumulator: each takes its results with `movclr`, so the next one finds them empty. The gain stage `FUN_4000112c` starts with a `mac.l` and relies on that.
- **[D]** No other code of the peer can run between the instructions of the audio interrupt. Its start (`FUN_40000db4`) writes the address of an `rte` (`0x40000404`) into all 256 vectors, then vector 96 (first `0x40000442`, which clears a flag and returns, at the end `0x40000934`, the audio interrupt); the only unmasked source of its interrupt controller is 32, that vector (`INTC0_CIMR` at `0x40000e3a`, level 3 at `0x40000e30`); after the start the program branches to itself (`0x4000106e`). The audio interrupt saves data and address registers only.
- Rule for our voice: set the mode, empty accumulator 0 first, restore the mode, and take every result with `movclr`. The verb of `<dk/fixed/q31.h>` does this inside its one asm statement. The flashed voice host does none of it (`runtime/platform/peer-audio/src/peer/entry.s` saves `d0`, `d1`, `a0`, `a1`).

## In the firmware (emulator), old voice against new

The two Syntakt tests `peer-store-sample` and `note-start`, with temporary instrumentation that was not committed. **[D]**

| Audio interrupt, instructions a frame | old voice | new voice |
| --- | --- | --- |
| stock tracks and one SHOT note, mean / largest | 95,900 / 97,400 | 92,500 / 96,100 |
| SHOT on all eight digital tracks, mean / largest | 135,800 / 144,000 | 111,500 / 115,600 |

- With eight SHOT voices the old voice ran longer than a frame of the emulator's clock model (126,600).
- The three captures of `note-start` (SHOT through the stock chain, 62,000 to 69,000 frames) are equal bit for bit. The captures of `peer-store-sample` are not comparable bit for bit: a capture with stock tracks only differs between two runs too.
- `MACSR` `0x20` and all four accumulators 0 at the entry and the exit of the voice and at the stock gain stage after it, with stock tracks playing.

## The finer reader of the other devices, priced here and not built

The reader of the Digitakt II and Digitone II (lane `loop-fade`: six points from the 256-phase table at twice the rate, then the 23-tap half-band; the frames themselves at the sample's own pitch) as a prototype for this CPU: mono, `mac.w` reads with 16-bit weights (tap 2 negated, so 32768 fits), `mac.l` half-band. Prototype and pricing script: `out/peer-dsp-reader/` (`proto.c`, `price.py`; not committed). **[D]**

| Block of 32 frames | instructions of the reader alone |
| --- | --- |
| at the sample's own pitch (today's linear reader) | 630 |
| pitched, every read inside the piece | 2,840 (the same from -12 to +19 semitones) |
| a note's first pitched block, in addition | 700 to 3,500 |
| a block with a read past an end of the piece, or in a short loop | 10,000 to 10,700 (a plain C path, not tuned) |
| with the loop crossfade, both pieces inside | 6,800 (the second reads and a C mix) |

- Difference to the model of the SHARC reader (`tests/support/fine_reader_ref.py` of that lane, version D): -151 to -152 dB on noise and on a saw with sines, at -12, -7, +1, +5, +12 and +19 semitones, forward, 20 blocks each. **[D]**
- Size: the table is 3,072 bytes (256 x 6 x 2), the block and first-block code about 1.5 KB, the crossfade code about 1.6 KB as it stands. With the voice of today (2.4 KB) that is about 7.0 KB without the crossfade and 8.6 KB with it; `voice_code_bytes` is 8,192. A build with the crossfade must share the kernel between the two reads, or take 128 phases (not measured in dB). The table cannot lie in the state (one copy for each voice, not filled by the module) or in the pool memory (the runtime's). **[D]**/**[O]**
- The stack of the prototype is 410 to 690 bytes; SHOT declares 204 today.
- **[O]** Eight voices: with this reader a voice is about 3,900 instructions and the host 2,300, about 49,000 for eight, more than the 40,000 that the emulator's model leaves free; four voices fit.
- **[O]** Reverse was not priced (the same kernel with a negative step).

## Open

- **[O]** Not heard and not timed on hardware The EMAC of the emulator follows the manual; `mac.l` with `movclr` in fractional mode has not been compared with a real peer.
- **[O]** A store of an accumulator right after a `mac` stalls the unit for 3 cycles (MCF5441x RM figure 5-9), and a write of `MACSR` takes 8. Instruction counts do not show this.
