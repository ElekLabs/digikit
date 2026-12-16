# 195. The song's tempo on the DSP (Digitakt II 1.17)

An effect that plays note lengths needs the tempo. The ColdFire already sends it to the DSP in every block. Marks as in AGENTS.md.

## Where it is

- **[D]** Halfword 108 (offset `0xd8`) of the ColdFire frame holds the tempo times 120: 12240 at 102.0 BPM. The frame is built at `0x80005348`, so the
  ColdFire address is `0x80005420`; the DSP's copy starts at `0x2558dc` (finding 04), so the halfword is at `0x2559b4`.
- **[D]** Measured on the emulator (DT2 1.17, DSP link responder): the frame was read before and after one press of UP in the tempo view. The display went from 102.0 to
  102.1 and this halfword from 12240 to 12252. No other halfword of the first 0x800 bytes changed.
- **[D]** The ColdFire writes it at `0x4002e98a` (`move.w (a0), 0x80005420`, with a0 = `0x402b67fe`). The stock DSP reads it at `0x1c2e5e` in FUN_1c2b24.
- The unit agrees with the free-running LFO rate 14400 (finding 04), which is 120 BPM.

## How a module reads it

`_dv_frame_hw` (core/dsp-voice, exported to run-time modules by core/dyndsp) returns halfword R0 of the frame copy: `R0 = 108; CALL _dv_frame_hw;`. It
clobbers R0 to R2 and I4. No flash is needed. A quarter note is 345600000 / value samples at 48 kHz. `alexdorfler/freefx` does this; the FX rig has a
stand-in that plays 120 BPM (`packages/sharc-rig-kit/standins/frame-hw.s`).

## Open

- **[O]** Digitone II: the rows of its frame start at the same offset `0xda`, so the halfword is probably the same. Not measured.
- **[O]** The value while the device follows an external MIDI clock.
- **[O]** The frame's step position or beat phase. An effect can match the length of a beat, not its start.
