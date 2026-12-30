# 112. DT2 1.17: the stock pan stage sums a voice pair unless its gate is 1

Trigger: the SHOT stereo machine on DT2 played a sum of L and R on both outputs, although the adapter wrote R into the odd voice buffer. Marks: **[D]** measured or read once, **[O]** open.

## 1. Measurement **[D]**

SHOT stereo machine in the emulator. Sample L = 440 Hz, R = 660 Hz, held note. DSP peeks and SHARC_WWATCH.

- The even voice buffer `0x8045b3c0` held pure 440 Hz. The odd voice buffer `0x8045b440` (+0x80 bytes) held pure 660 Hz.
- The pan-stage output planes `0x252df8` and `0x252e78` were bit-identical: outA = outB = 0.086 * (inA + inB). Least-squares fit, residual about 1e-19.
- The pointer table `0x24ef2c` holds 32 distinct voice buffers (`0x8045b3c0 + 0x80*v`).

## 2. The pan stage **[D]**

Pan stage `FUN_1c642a`, loop `0x1c7040` over 16 voice pairs. At `0x1c7050` it reads a gate word from table `0x24f16c + 8*pair`:

- Gate 1: stereo-pair path `0x1c705f..0x1c7155`. Plane A = inA * level_A * cos-law(panA) from table `0x8055c440`. Plane B = inB * level_B * sin-law(panB) from `0x8055c640`. No cross term, so pan acts as a balance.
- Gate 0: matrix path `0x1c71ec..0x1c7350`. Audio loop `0x1c7329`: outL = gL(panA)*A + gL(panB)*B, outR = gR(panA)*A + gR(panB)*B. Both voices are panned and summed.
- Other values: the pair is skipped (`0x1c7158`).

## 3. Where the gate comes from **[D]**

- At the end of each pair iteration (`0x1c7158..0x1c7167`) the gate is copied from word +0xd8 of the even voice's param record. Record base `0x2506ec`, stride 0xdc bytes. The even voice of track t is at `0x2506ec + 0xdc*2t + 0xd8 = 0x2507c4 + 0x1b8*t`. The gate lags one frame.
- The only writer of +0xd8 is the stock sample note-on `DM(I5+54) = R2` at `0x1c335b` (block `0x1c3329` in `FUN_1c3289`). **[C]** An earlier version said that it writes 1 for every sample note: it writes 1 for a stereo file and 0 for a mono file (the record read while the stock sampler plays each, `shot-pair-gate` on DT2).
- The unpack `FUN_1c24e9` never writes it.
- The slot stereo byte `0x405ba368[slot]` is a load-time flag only ([finding 109](109-dt2-stock-pool-borrowing.md)).

## 4. Fix and result **[D]**

**[C]** The first fix (commit 6eb7b8af) wrote 1 to +0xd8 from the dispatcher, after the machine had rendered, every block. That is too late for the first block of a note: the stock note start (`0x1c335b`) has already written 0 for the track, the voice code `FUN_1c642a` compares the gate against the old one (`0x1c6a37`) and zeroes the level (`0x1c6a52`), so L was silent for the first 32-frame block (R was not, it takes the other path).

Now two writers set gate = 1, the same value for the same reason:

- the dispatcher, after a render that returns `DK_STEREO` (machine contract 1.2), as the first fix did. It covers the note that first shows that the machine is stereo, and an image whose block hook does not set the gate. In the same branch it sets `DK_ROW_STEREO` (bit 31) in word 23 of the machine's voice row.
- the block hook `_dv_block` of core/dsp-voice (stock site `0x1c307a`, after the note start and before the call of `FUN_1c642a`, [finding 189](189-dispatch-empty-slots.md)), before the first voice of the block, on every track whose type is a row with `DK_ROW_STEREO`. It covers every later note. It skips a disabled row (word 10 is the row's type: parked because its module left, or disabled by the guard), which renders nothing but keeps the bit until the row is published again.

A track of another type keeps the gate it has. Nothing resets the gate at the end of a note. The record base is the anchor `dsp.voice.value.param_record_base`.

**What decides "stereo".** Row word 23 is the adapter's state since the load (bits 0 to 15: the tracks whose state was zeroed). The machines service writes 0 there when it publishes a row, so a load, a reload and a replacement forget the bit. It belongs to the machine, not to a track. The module file, the service ABI and the card hold nothing for it (`sdk/dsp/contract/dk_dispatch.inc`). **[C]** Intermediate versions took the flag from a voice word of the module file, then from row word 14.

**The first stereo note after the machine loads starts summed**, as on main before the block hook, because the hook runs before the machine has rendered. **[D]** `shot-pair-gate` on DT2 1.17 in the emulator. The file's planes do not cancel (L = +8000, R = -4000, both with a click on frame 0). A is the level of L on the left output in a later note, B the level of R on the right:

| Frames | Left output | Right output |
| --- | --- | --- |
| 0 to 31 | (A + B) / 2 | (A + B) / 2 |
| 32 to 63 | split, ramping from half to full level | the same ramp |
| from 64 | A | B |

So no block is silent with normal material: for 32 frames (0.67 ms) both outputs carry a mono mix of both planes. **[C]** An earlier version said that frames 0 to 31 are silent: that was a file with R = -L, so the sum cancelled.

Every later note, on any track with the machine, is right from its first frame. On main before the block hook **[D]** (0598bc4e39) every later note's left output was silent for frames 0 to 31 and ramped in over 32 to 63.

While the hook walks the rows of the registry, each row with the bit runs one hardware loop of 8 over the type cache (two tracks a word): the gate of track t is at byte `0x2506ec + 0xd8 + 0x1b8*t`, and the store is conditional on the type word matching the row. It saves I4, I5 and L5 around the loop. The rig tests `dsp-pair-gate.rig.test.ts` (which gates the hook writes, which registers it keeps) and `dsp-stereo-pair-machine.rig.test.ts` (who sets the bit, and each writer without the other) of `runtime/platform/dsp-voice/tests` hold this.

Device result, **[D]** (`shot-pair-gate`, DT2 1.17, against the stock sampler on the same file): on repeated, retriggered and choked notes, and on the first mono note, both outputs start on the same frame and each plays its own plane from that frame (the file has R = -L/2 there, so L + 2R = 0 frame for frame; the mono file L - R = 0). The limits against the stock note: the steady level matches within 0.002 (about 0.017 full level), and the click peaks differ by up to 0.0034 on a peak of 0.066 (the test allows 0.005). The first note after a machine change is compared with stock from frame 100.

## 5. Open

- **[O]** The conditions that snap the gain ramp when the gate is 1 (`0x1c70e2..0x1c7104`) are not analysed. Observed only on track 0.
- **[O]** The first stock note after a track leaves our stereo machine does not start on both outputs together. **[D]** DT2 1.17 in the emulator, track 1, stock sampler on a constant-level file (L = +8000, R = -8000, or mono +8000), after the same track played SHOT:
  - stereo file, first note: R starts 29 frames after L (onsets 18948 and 18977 in the capture). Peak of the first 32 frames from the L onset: L 0.01731, R 0.00162. |L + R| reaches 0.0157 (0.000006 on a clean note).
  - mono file, first note: R starts 1 frame before L, and |L - R| reaches 0.017.
  - second note of either file: both outputs start on the same frame and are the same.
  - both notes before SHOT played on the track: clean.
  - It happens with the block hook and also without it, with the dispatcher's gate write alone, so the block hook is not the cause. The cause is not analysed. The gate record read during the note is correct (stereo 1, mono 0).
  - Reproduce: `shot-pair-gate` on DT2 (`pnpm nx:pilot run digikit/shot:test-device--shot-pair-gate--dt2`); `pair-gate.json` in its artifact folder gives the onsets of both outputs under `stock-dc-after`, note 1 of each file.

[Finding 96](96-stereo-machine-processing.md): "the pan stage scales the pair's two buffers independently" holds only on the gate-1 path.
