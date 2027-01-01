# 209: the Syntakt's `link` and `zero` DSP modes

Marks: **[V]** verified against image bytes by a second agent, **[D]** measured or read once here, **[O]** open, **[C]** corrects an earlier claim. Date 2026-12-18.
Image: st 1.42, peer wire version 9 at the time, 10 since (`runtime/platform/peer-audio/src/wire.h`).

## Result

- **[D]** A device whose DSP is a peer CPU (`[capabilities] dsp = "peer"`) has the DSP modes of the other devices. `link` is the default of a test that names none. The Syntakt boots, runs MAIN's audio frame and keeps its block counter at 1500 a second without the peer program, so a key press no longer pays for a second ColdFire core.

| mode | what runs on a peer-CPU device | the mailbox (0x600..0x7ff of the link window) |
| --- | --- | --- |
| `link` | MAIN, the audio frame clock, the six boot IRQ4; no peer program | answered by `periph::peer_wire` in every frame after the boot handshake: epoch, version, heartbeat, every command of `enum PeerAudioCommand` |
| `zero` | the same | untouched: the version word stays what the stock firmware left, the runtime's peer link stays offline |
| `cold` | MAIN and the real peer program (the peer CPU model, finding 136); no ready snapshot | answered by the program |

  `sharc` is not a mode of this device: `dspOnDevice` (test-support `session-policy.ts`, the one mapping of device capability and asked mode, used by `Session.start` and `rigPlan`) turns it into `cold`, the peer program. `DIGI_DSP_FORCE` (the SHARC link-memory equivalence proof) applies to a SHARC device only; a peer-CPU device keeps its declared mode. A peer-CPU device has no code channel, so its `link` refuses `startEmpty`. The daemon takes the mode as it does elsewhere, `--dsp link|zero` (no ColdFire snapshot: the device boots every image cold); the default of a daemon without the flag stays the peer program, so the workbench and the desktop app keep the peer and its audio.

- **[C]** (2027-01-01) Until this date a busy MAIN lost audio frames in `link` and `zero`. The run batches were cut at the frame deadline only with a peer CPU, so the frame source skipped frames (`frames_dropped`, none merged): 203 of 6,900 while a module kept the UI task busy, which ran the sequencer about 3 % slow. Batches now end at the deadline. Syntakt timing measured in `link` or `zero` between 2026-12-18 and this fix is in doubt where MAIN was busy: the LED write rate of [205](205-trig-leds-and-trig-writes.md) ("210 a second on the ST"), and the block rate above, which was read with MAIN idle. Peer program (`cold`) runs were not affected.

## What the link model answers

`PeerWireModel` (`packages/emulator/periph/src/peer_wire/`) is a port of the receiver's mailbox code (`peer/frame.c`, `host_body.h`, `pool_body.h`) as data, run once for each frame the frame source fires after the boot handshake:

- **[C]** (2026-12-25) the model's first frame comes after the boot handshake (the sixth IRQ4, where the real receiver enters its frame loop, finding 136). Before, it ran with the first audio frame; the stock fill of the mailbox (`peer_window_fill`, stored at IRQ4 #1) then wiped the version word, MAIN's `PeerLink` stayed OFFLINE, and a module with a peer voice failed with `E_DSP_XFER` about 55 s after the boot. Until this fix no voice was ever installed in `link`. That hid a second fault: the model took only packed voices of ABI 3 and refused digikit/shot (ABI 4, one header word more for the playhead) with INVALID. It now takes the ABIs and header sizes from `dkheader`, as the receiver takes both;
- the first frame writes the epoch (1) and then the version word (`PEER_AUDIO_V10`), as `peer_audio_frame` does; every frame adds one to `heartbeat`;
- a request with `request != response` gets `result`, and `response` is written last. VOICE_WRITE stages the first 44 halfwords of the payload (its header); VOICE_INSTALL checks what the receiver checks (header, contract, state and pool geometry, defaults, ranges, the machine type being free), sets `voice_types`, and answers IN_USE for an installed type, INVALID for the rest; VOICE_RETIRE (with the kept pool of `offset` 1) and VOICE_COUNT; the pool commands keep per-entry state with the first-fit heap accounting of `peer/pool.h`, answer the reserve token in `generation`, NO_SPACE when the heap has no room, and POOL_FREE the largest free run in frames; STATS answers a zeroed block; the three renderer commands keep the receiver's bookkeeping (`peer/renderer.h`: the staged chunk, the active generation) and answer as it does, INVALID included, and `renderer_generation` follows the active renderer after every command;
- the geometry (voice types, slot size, code size, pool entries, heap bytes, mailbox offset, tracks) is read from `[adapter.peer_audio]` of the device file, never written again in Rust.

What it does not model: no voice plays (`voice_starts` stays 0, and the statistics block is zero, though the real receiver counts frames after VOICE_COUNT); no PCM and no renderer code is stored. **[D]** None of these is read by MAIN's runtime (`voice_starts` has no reader outside the peer's host tests). The playhead word answers no position under the generation of MAIN's selection, as the receiver does for a voice that does not run. A request it cannot answer is an error.

**Intended difference.** Every command of `enum PeerAudioCommand` is answered as the receiver does. A command number that is not in it (the removed 1 to 4, 8, 9, 12, or one above 20) is not answered: the real receiver says INVALID, the model deliberately does not (a test that sends one has found a wire change or a bug, which should fail loudly, not pass on a reply): it stops the run with `peer link model: command N ... is not one of enum PeerAudioCommand` through the emulator's fault (`Runtime::set_error`, as `PeerCpuStopped` does). The version, the commands and the replies are generated for both languages from one table (`patchkit-gen/src/peer_wire.rs`). `peer_wire/header_tests.rs` fails when a field of the mailbox (`wire.h`) or a word of the voice header (`peer/payload.h`) moves. **[C]** (2026-12-25) It did not cover the voice header before, which is how the model fell behind ABI 4. The machine constants and the playhead's generation mask are still copies without a check.

## Snapshots

The board's peer section is `PEE4` (`PEE3` plus the model's state, `PEW2`) in `link`, and `PEE3` in `zero` and `cold`; the `PEE3` bytes are unchanged. A peer with a model refuses every other section, and one without refuses `PEE4`, each with an error that names the mode, so a snapshot is never misread across modes. The engine's store already separates the modes by file name (`-link`, `-zero`; `DspMode::snapshot_suffix`), as for a SHARC device, so the store key of test-support needs no mode. **[D]** `board::tests::a_link_snapshot_round_trips_and_a_restore_into_another_mode_is_refused`.

## Proof

- **[D]** Record and replay. `DIGI_PEER_WIRE_LOG=DIR` makes a running peer program write each mailbox exchange (command, bank, generation, offset, count, the header or range words of a voice write, result, `generation` and `voice_types` after, the STATS block) as one line. Recorded from the real peer on the Syntakt tests `smp-click`, `smp-turn`, `peer-load-rate`, `peer-store-sample` and `glyph-peer`: 17,245 exchanges in 7 streams (17,151 of them one 3.84 M frame sample load), replayed into the model by `periph/tests/peer_wire_replay.rs`: 0 mismatches in result, `generation` and `voice_types`. Two short streams (no firmware bytes, only protocol words) are checked in under `periph/tests/fixtures/peer_wire/`; longer ones are replayed from `out/peer-wire/` when present.
- **[O]** The real streams hold only VOICE_WRITE (10), VOICE_INSTALL (11), POOL_RESERVE (15), POOL_WRITE (16) and POOL_PUBLISH (17). RETIRE, COUNT, CLEAR, FREE, STATS, NO_SPACE, IN_USE and INVALID are proven by the unit tests against the C source only, not against a recording.
- **[D]** Device runs in `link` on st (default mode): `sequencer-length` and `sequencer-leds` pass (waits for heavy slots dominate the wall time: 1,113 s and 2,279 s in one batch with builds). The main screen in `zero` mode shows no DSP BOOT FAILURE; `dk:dev` takes no `--dsp`, so the same look in `link` was not taken.

## Cost

**[D]** From the trial that this mode replaces (same frame clock, responder without the model): the Syntakt boots (status word 0x41bbf448 == 6), the block counter runs at 1500 a second of emulated time, a snapshot saves and restores, and it costs 2.1 to 3.2 times less host CPU than the peer program. The model adds one mailbox pass per frame (a few word reads and writes); not measured separately.

## Open

- **[O]** The tests that declare `dsp: 'cold'` on the Syntakt keep the peer program (listed in the PR text). `smp-click`, `smp-turn` and `glyph-peer` assert UI and sound-object words and may move to `link`; `peer-store-sample` and `peer-load-rate` read what the peer program did and stay.
- **[O]** Hardware: the model is proven against the emulated peer program only; the first real-Syntakt session should check that MAIN's `PeerLink` reaches RUNNING with the real receiver as it does here with the model.
