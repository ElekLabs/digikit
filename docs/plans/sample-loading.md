# Sample loading (plan, 2026-12-15)

Status (2026-12-18): the next PR after #1220 ([syntakt-pages](syntakt-pages.md)); not started. The two open questions below wait for Em.

Goal: load samples from the card without stalling the UI, and decide when each device loads them. Today the digikit pass in the UI task reads and writes samples itself, so a long sample makes the UI stutter. On Syntakt an 80 s sample takes about 14 s.

## Evidence

- **Tasks** ([finding 133](../findings/133-storage-concurrency.md)): the RTOS is a custom priority-preemptive kernel. Priorities: MIDI 7, UI 6, SampleLoader and the digikit I/O task 3, BgWorker 2.
- **Digikit I/O task**: `dk_io_post` runs a job on it (16 KiB stack, 8 job slots) and completes it in the UI task. `Handoff` (`runtime/core/abi/src/handoff.rs`) carries data across. Precedents: `StoreJob` in `services/project` and `PeakJob` in `services/samples`.
- **Card reads** block on a semaphore behind a global mutex. DMA lets other tasks run meanwhile. `SampleStore` is called from the UI task only.
- **Stock DT2** ([80](../findings/80-sampler-capacity-and-replacement.md), [109](../findings/109-dt2-stock-pool-borrowing.md)): `ReloadAllSamples` (0x4004e8be) runs on the SampleLoader worker at boot, on a new or loaded project, after a received settings dump and after card repair, into a 400 MiB pool (0x19200 pages of 4 KiB). On overflow the UI shows "SAMPLE POOL FULL".
- **Stock Syntakt** ([142](../findings/142-syntakt-sample-storage.md)): preloads 64 slots to the peer at boot only.
- **DN2**: the digikit page transport is a worker job.
- **Ceiling**: the Syntakt peer mailbox carries about 336k frames/s, so 80 s should take about 11 s. Measured: 14 s. A background task makes the UI smooth; it does not make loading faster.

## Phases

| Phase | Content | Effort | Confidence |
| --- | --- | --- | --- |
| 1 | Card reads in a `dk_io_post` job that fills a ring. The UI pass only drains the ring into `store.write`. All devices, no new anchors | 3 to 5 days | medium |
| 2 | Policy: selected slot first, visible loading percent, per device either preload within a budget or load on demand | 2 to 3 days | medium |
| Stopgap (optional) | Time-budgeted loading in the UI pass | about 1 day | high |

Payoff: a smooth UI during loads on every device, and a basis for progress display. Risk in phase 1: the store lock taken from the I/O task, because `SampleStore` assumes the UI task. The ring keeps all `store.write` calls in the UI task, which avoids this; check it with a unit test over a fake store before any device run.

## Open questions for Em

1. Which policy per device: preload within a budget (stock Syntakt style) or on demand (selected slot first)?
   - Recommendation (proposed, not decided): one policy on every device: the selected sample first, then the rest of the project's pool as memory allows. This is a separate PR from the waveform work ([syntakt-pages](syntakt-pages.md)).
2. What should DT2 show when the pool is full: stock "SAMPLE POOL FULL", or our own message with the slot?
