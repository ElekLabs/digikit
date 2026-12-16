# Handover 2026-12-15: Syntakt

State of the Syntakt work. PR #1126 is hardware-proven and approved; it merges after the patchkit-split main merge. Designs: [syntakt](../plans/syntakt.md), [peer DSP](../plans/syntakt-peer-dsp.md), [peer machines](../plans/syntakt-peer-machines.md), [sample loading](../plans/sample-loading.md), [pages](../plans/syntakt-pages.md). Findings: [142](../findings/142-syntakt-sample-storage.md).

## What it is now (hardware-proven)

- **Peer heap**: 64 MiB. The boot-timing problem is fixed.
- **PeerLink** owns the lifecycle of the link to the peer CPU: epoch, heartbeat and reconcile.
- **Peer event channel**: `PEER_STAGE` and `PEER_EVENT`. STATS sits outside the 4 KB-mirrored window.
- **Fast sample loading**: the interrupt-time pump moves samples to the peer. An 80 s sample loads in about 14 s.
- **Machines service** owns the module-row turns. P-locks pass to the stock rows.
- **Tune role** `DK_ROLE_TUNE` and the frame field `word_steps`. A shot plays at the sample's own speed for note 60 (Syntakt displays 60 as C5).
- **SMP slot glyph.**

## Decisions (Em)

- Absence fails the build (#1129 plan step 9).
- Machine and FX services are generic hosts. A module declares intent (params, ranges, glyphs, roles); the service owns the per-device mapping, the turn and the draw.
- Stock rows are used only for storage, p-locks, LFO, CC and saving.
- Platform C and asm only for firmware hook shims, peer-CPU code and measured-tight interrupt paths. Other platform logic is Rust, migrated when touched.
- Instrumentation is opt-in (only while a log sink listens). The peer boot steps are always written.
- Device and emulator runs are batched at the end. Measure on hardware before theorising.

## Open follow-ups

| Item | Owner / next step |
| --- | --- |
| Encoder feel against stock | Design-system session. Study the stock encoder `FUN_400f6a96` on Syntakt and calibrate |
| Sample loading off the UI pass, and a loading policy | [sample-loading plan](../plans/sample-loading.md); Em decides the policy first |
| Picker opens on the current slot | Syntakt shot picker; next: open at the slot of the current shot |
| Event record at window 0x5b0 is overwritten by the stock boot fill, so boot steps 1-4 are lost on hardware | Needs another slot; pick one and move the record |
| Load progress in percent instead of QUEUED | Part of sample-loading phase 2 |
| Shot overlay page on Syntakt | Built on #1220 (`feat/st-second-page`); Em checked it on a real Syntakt 2026-12-16 (SMP and END glyphs, encoders work). Not merged |
| The shot's wave page is missing on Syntakt (`page_rows = 0`) | Built on #1220; works on a real Syntakt (2026-12-16). Not merged. [Plan](../plans/syntakt-pages.md). Finding 177 is corrected: the 0x4022b390 table is a mute-destination list |
| Waveform page faults and playhead, all devices | Approved 2026-12-16, built in #1220 after the design-system batch merges. [Plan section](../plans/syntakt-pages.md#waveform-page-all-devices-em-approved-2026-12-16-built-in-1220-after-the-design-system-batch-merges) |
| Per-target coverage check | Add a check that each target has every declared row, page and hook |
| Peer-audio MAIN-side logic to Rust | Migrate when touched |
| FX service on the host model | Audit: borrowed Delay templates, no roles, silent device gaps, late limits, route amounts not p-lockable |
| SHARC lifecycle probe on DT2 and DN2 | `dsp_restarted` has no source; link timeout is 0.6 s |
| Emulator gaps | Stock MAIN re-stream after a peer restart is not modelled; stock sample upload is not modelled |
| Value labels, milestone A | Planned |
| Syntakt FX | Signal chain P2 and P3 |
| Shot flow tests for DT2 and DN2 | Done in part on `test/st-flows-emu-fidelity` (unmerged); mirror the rest |

## Next

1. Em's choice of loading policy per device, then sample-loading phase 1.
2. Waveform page fixes ([plan](../plans/syntakt-pages.md)), then the picker and progress display.
3. One batched device and emulator run at the end of the milestone.
