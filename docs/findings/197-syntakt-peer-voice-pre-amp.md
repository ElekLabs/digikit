# Syntakt peer voices enter the stock chain before the filter and amp

Marks: **[D]** read from image bytes or measured once here, **[O]** open. Nothing is **[V]**: a second agent has not checked the bytes. Syntakt OS 1.42, section 7 (peer ColdFire image, loaded at 0x40000400).

## Result

- The peer audio interrupt `FUN_40000934` calls the machine stage `FUN_40004324(buf, rec, start, release)` with `jsr` at 0x40000a34 (operand word 0x40000a36). Four arguments are pushed; the caller pops them later (`lea 0x24,SP` at 0x40000a6e, shared with the calls of `FUN_4000112c` and `FUN_40002320`), so a wrapper returns with the arguments in place. **[D]**
- After the machine stage come `FUN_4000112c`, `FUN_40002320`, the filter loop (`FUN_400019d6` at 0x40000a94) and the amp (`FUN_4000168e`, `jsr` at 0x40000abc, operand 0x40000abe), all in place on the lanes `0x80003840 + 0x80 * v` (32 x Q31). **[D]**
- `core/peer-audio` now patches the operand at 0x40000a36 instead of 0x40000abe. The wrapper calls the stock machine stage first, then `peer_audio_frame` (same arguments as before; the lane buffer is the first stack argument), so the digikit lane replaces the stock machine's lane and the stock filter and amp run on it: the order of the Digitakt II and Digitone II. The amp call is stock again. D2, D4, A2 to A5 are kept by the callees and by the C code; the wrapper saves D0, D1, A0 and A1 as before. **[D]**
- Consequence: the AMP and FILTER pages shape every peer machine, and the stock AMP defaults (ATK 0, HOLD 0x4000, DEC 0x7f00, SUS 0x6400, REL 0x2000, MODE 0x100) apply. Em accepted this. **[D]**
- A voice still ends at `DK_DONE`, a retrigger or a kill; the stock amp can silence the audible note earlier but the host does not see that. Skipping the overwritten stock render and ending voices from the post-amp lane stay out of scope. **[O]**

## A note start: the voice opens one block after the start bit

- **[D]** On a start, `FUN_40001476` sets amp state 5 when the start argument and the AMP word AENR (record + 0x82, frame `0xe0 + 0xe*v + 0xc`) are non-zero (bytes 0x400014dc..0x400014ea), ramps the lane down from the amp's level word by 1/32 of it each sample (loop 0x400015cc..0x400015e0), and leaves state 2 before the same call returns. State 5 is therefore never readable between blocks: the amp words at `0x800049e0 + 0xc*v` (state, counter, level) read 0, then 2 for the block of the start, then 0 with the counter at 32.
- **[D]** Measured once (st 1.42, emulator, SHOT on track 3, AENR 0x0100, a note after an earlier one that the amp still held): a peer PC profile of the window of one start counts 32 executions of each instruction of the ramp loop (0x400015d4..0x400015e0), so state 5 ran for that one block. The level word read before the start was `0x80000000` (unity: the ramp starts from full level).
- The machine stage sets the start copy that the class code reads at the end of the block of the start, so a stock machine sounds its new note from the next block. The host therefore holds a start for one block (`PeerVoice.pending`, `peer/host_body.h`): the old voice renders in the block of the start, the new one opens in the next. **[D]** Measured (`note-start.device.test.ts`): first, repeat and retriggered notes begin at file frame 0 with a first pulse of 64 frames like the later ones and no fall in the first 64 frames; L and R differ by a constant 24-bit offset of the outputs (about 3.6e-7, in silence too). Before the change the first 32 frames fell from near full level to 0.

## Proof

`modules/machine/digikit/shot/tests/syntakt/peer-store-sample.device.test.ts` (st 1.42, 2026-12-11, all 8 tests pass): the AMP and FLTR pages are driven through the encoders (stored words follow, the frame follows at the next trig), the numbers are the captured PCM's (20 ms window RMS).

- AMP page, ENC B (HOLD, index 41) 0x4000 -> 0, ENC C (DEC, index 42) 0x7f00 -> 0: note length (window RMS at or above 10 % of the peak) 100 ms -> 20 ms, peak window RMS 0.00464 -> 0.00028 **[D]**.
- FLTR page, ENC E (FREQ, index 28) 0x7f00 -> 0: RMS over the note 0.01094 -> 0.00001 (on the second SHOT track, default AMP) **[D]**.
- Page encoders found on the device: AMP page A ATK (40), B HOLD (41), C DEC (42), D SUS (43); FLTR page E FREQ (28), F RESO (29), G TYPE (27) **[D]**; C and D of the AMP page and E of FLTR did not move upward because DEC and FREQ stand at their maximum.

## Level: the gain stage reads knob position 7 as its level, not a constant 6 dB

**[C]** The first runs' "35 dB" and the later "6.02 dB" were both misreadings. Measured here (st 1.42, emulator, the test's fixture, one 100 ms SHOT note on track 3, per-lane energy of the lane after the hook against the lane the next block finds after the stock chain, so the stages between machine stage and DMA are measured together **[D]**):

- Before the move (hook after the amp, no stock stage on the lane): peak **-25.66 dBFS**. The "-37.6 dBFS" of the run of 2026-11-29 that the first version of this finding compared with came from other conditions and is not a baseline of this fixture **[C]**.
- After the move with the host as it was: **-43.6 dBFS**; chain gain on the lane -18.1 dB (energy ratio over the note). A stock voice of track 1 at its default knobs: -11.9 dB.
- `FUN_4000112c` is not a plain gain: it builds per-voice terms from the halfword at record + 0x50 (`2 * w * w`, then a linear map to 0.153 .. 1.0: `w = 0` gives `0x13a57c52`, `w = 0x5a00` gives `0x4936fc0b`, both read from `0x800083f0` on the device) and ramps the lanes with them over the block (the second half of the function, mac/msac pairs). The record is built by the interrupt before the machine stage from the frame; record + 0x50 is **frame word 9, knob position 7** (index 26). A stock machine has a value there (track 1: `0x5a00`). SHOT's seventh parameter sits in that word and was 0, so the stage ran it at -16.3 dB. **[D]**
- The amp (`FUN_4000168e` -> `FUN_40001476`) is not the cause: the hold state of a fresh voice leaves the lane untouched (the first run's argument), and the lane levels above are before it.

Fix at the owner: the voice host writes `PA_RECORD_LEVEL` (`record_level = 0x7f00`, the stock knob top, `[adapter.peer_audio]` of devices/syntakt.toml) into `PeerRecord.level` (ports/fw/peer.toml) of every track it plays, through the machine stage's second argument (`records`, new last argument of `peer_audio_frame`). The seventh parameter of a module stays a parameter (the host reads it from the frame copy, not from the record). Result: **-33.96 dBFS** (`-33.98` on the repeat, track 5 `-19.14`), against -43.6 before the fix and -25.66 before the move. The remaining 8.3 dB below the lane is the stock chain at its knob top: a stock voice passes the same stages and its lanes peak at 0.5 to 0.73 before them and 0.08 to 0.10 after them (probe of the lane maximum before the gain stage and in the next block, track 1, 3 and 5 stock machines), so a full-scale digikit voice leaves the chain about 11 dB hotter than a stock voice at its default knobs and no headroom is lost **[D]**. The test's level floor is back at -40 dBFS.

- **[D]** The write cannot outlive a digikit track: the ISR stores record + 0x50 unconditionally every block for all 8 tracks (`move.w (0xe0,A3),(0x6c,A2)` at 0x400009ac, source frame 0x800080e0 + 0xe*t, record stride 0x8e at 0x400009d6, loop 0x40000978..0x400009e8 after the frame copy at 0x40000966 and before the render call at 0x40000a34). A track switched back to a stock machine gets its own knob 7 level on the next block. Digikit voices read their parameters from the frame copy, not the record, so knob 7 of a digikit machine is unaffected.

## The seventh parameter, measured

st 1.42, emulator with the peer program, SHOT on track 3 with a seventh parameter on knob position 7, the peer voice's `params[6]` written to free peer memory by a temporary probe **[D]**:

- `params[6]` equals the sound word after knob turns (0 to 0x7f00) and after a project save and load; it follows a step lock and an LFO aimed at the word.
- The track's level does not change with the value (peak 0.0202 at every value); the LEV knob changes the level and leaves the word.
- A change to a stock machine writes that machine's default into the word again (the track sounds as before SHOT); a change to SHOT writes the parameter's default, 0.

## Pokes of the sound object

The earlier test wrote AMP and FILTER words into the sound object directly (`soundObjectAddress`, offset 0x14 + 2 * index): the word changed in memory but the three note envelopes were identical, so the frame did not take the poke **[D]**; the firmware's own setter (the encoder path) moves the stored word and the frame follows at the next trig. The cause (a dirty flag or a second store the setter writes) is not isolated **[O]**.

## Cost of the stock machine stage for a digikit track

Peer PC samples (`cf.profile {core: "peer"}`), one 450 ms note on track 3 with SHOT on tracks 3 and 5 loaded: 2,024 frames, 181,533,418 instructions in the frame handler = 89,690 per frame **[D]**. `FUN_40004324` itself (0x40004324 to 0x400044e2) executes 364 instructions per frame **[D]**. The class-0 control and render functions (0x40006968 to 0x40006d7c) have no row among the 400 heaviest PCs (each PC under 28 instructions per frame), so their cost is bounded only: under 28 per PC per frame **[O]**. The dominating routines are the filter FUN_400019d6 (15,944 per frame), FUN_4000290e (20,736) and the code after 0x40000db4 (stack and idle, 36,879) **[D]**. The class-byte patch of phase 3 is not worth it by this measure.

## Declaring the sites in ports/fw

`cf.peer.fn.machine_render` (0x40004324) and `cf.peer.site.machine_render_operand` (0x40000a36) are declared in `ports/fw/peer.toml` with the rule kind `cf_peer_words` (a masked signature over the peer program, `tools/patchkit/port_resolve.py`; unit tests `tests/patchkit/test_port_peer_words.py`). The resolver writes `space = "peer"` on such an anchor, and `patchkit apply` reads it from the peer program: `Space` in `packages/patchkit/src/port.rs`, `Mem::read_anchor` and `apply/peer_image.rs` (the `cf2` section at `[container] cf2_base` of the device file; the container records destination 0 for it), `AnchorView` likewise. A patch op, a hook or a write that names a peer anchor is refused (`main_space`). core/peer-audio takes both addresses from the anchors (`[object.externs]` of its module.toml), the only literals left in `entry.s` are the image, entry and stack of the stock program.

## Stock drive

Em's decision: digikit voices on the Syntakt keep the device's stock drive colouring; overriding it is a follow-up (below). The device file declares it as `[capabilities] stock_drive = "stock"` (devices/syntakt.toml; the other devices have no such key, which reads as `none`). The voice-path test chooses its harmonic expectation from that capability.

- **[D]** The stage is the stock gain stage `FUN_4000112c` (call operand `0x40000a48` in the audio interrupt). Besides the level-dependent gain above it is a soft saturator: its transfer curve has a gain of about 2.5 near zero and a ceiling of about 0.3 of full scale. A sine through it gets odd harmonics.
- **[D]** At the record level the host writes (`0x7f00`, `record_level` of `[adapter.peer_audio]`), one run of the fixture sine (`test/sine`, note 60) measured peak -18.5 dBFS and h2..h6 = -61.9, -17.2, -70.9, -29.2, -77.1 dB re the fundamental (the even harmonics are far below -30 dB). `services/machines/tests/voice/voice-path.device.test.ts` pins these two values with a band of +-2 dB (case "the stock drive colours the fixture sine with odd harmonics").
- **[D]** Stage knock-outs (each stock call operand patched to an `rts` stub; `test/sine`, C4, fixed 0.25 FS sine, final PCM, harmonics h2..h6 in dB re the fundamental):

  | Path | h2..h6 | Verdict |
  | --- | --- | --- |
  | all stages (control) | -61.9, -17.2, -70.9, -29.2, -77.1 | h3 fails the clean bound |
  | without the filter `FUN_400019d6` | h3 -17.2 | unchanged |
  | without the pair stage `FUN_40002320` | h3 -17.2 | unchanged |
  | without the amp `FUN_4000168e` | h3 -17.2 | unchanged |
  | without `FUN_4000112c` (operand 0x40000a48) | clean | passes |
  | without all four | clean | passes |

- **[D]** Lane captures (host lane, then after each stage): the host lane has h3 -77 dB; after `FUN_4000112c` h3 is -17.2 and h5 -29.2; the pair stage and the amp keep those values. Transfer curve of the stage: a soft saturator, gain about 2.5 near zero, ceiling about 0.3 FS (0.25 FS in gives 0.283 out). MACSR on entry is 0x20 (fractional, no saturation mode).
- **[D]** Record level (the only host-owned input of the stage; term = 0.153 + 0.847 * 2w^2):

  | Record level | Peak | h3 | h5 |
  | --- | --- | --- | --- |
  | 0x7f00 (host, knob top) | -18.5 dBFS | -17.2 dB | -29.2 dB |
  | 0x5a00 (stock default) | -19.4 dBFS | -21.6 dB | -35.5 dB |
  | 0x3400 | -22.0 dBFS | -27.4 dB | -43 dB |

  A clean sine (h3 < -30 dB) needs about 0x2800 or lower, about -25 dBFS peak (not run). Stock voices reach the stage at 0.5 to 0.73 FS, so they are saturated by design.

### Follow-up (not built)

The plan that would hold this (docs/plans/signal-chain-model.md) is not on this branch (lane `lfo-shapes`, branch `feat/signal-chain-model`); until it lands the design stays here.

- `dk_machine_set_tone(m, DK_TONE_CLEAN)`: a machine asks to skip the stock drive. On a device with `stock_drive` the peer host needs a hook around the call at `0x40000a48` (replace the call target for the tracks that asked for clean). Estimate: about half a day.
- `dk_machine_param_set_role(p, DK_ROLE_DRIVE)`: a parameter of the machine sets the record level word (`PeerRecord.level`) instead of the fixed `0x7f00`, so the author chooses the drive.
- Owner: the machines service (it holds the machine descriptors); the peer host reads the choice per track. Both calls are capability-gated (`stock_drive`), additive SDK calls with their own `since`; on a device without the capability they are accepted and have no effect.

## Open

- `FUN_40002320` (the pair stage, state at 0x800088a0) and the exact mapping of the level word through `FUN_4000112c` (the table at 0x800081b0, the crossfade for words up to 0x7ff) are not decoded further; the measured gain at the knob top is -8.3 dB **[O]**.
- A voice still ends at `DK_DONE`, a retrigger or a kill; the stock amp can silence the audible note earlier but the host does not see that **[O]**.
