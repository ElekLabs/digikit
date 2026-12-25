# 242. When the sequencer reads the first trig of a queued pattern

**[D]** DT2 OS 1.17. Image reading and ColdFire emulator observations from [#1058, finding 161](https://github.com/ElekLabs/digikit/blob/79071311a4030761153c022892cae48bf89d1f2a/docs/findings/161-pattern-change.md). Steps below are zero-based. The probe observed trig reads, with no audio DSP running.

## Stock order

1. The pattern pages and chains share `0x400d7712`. A pick copies requests to the ring at `0x43158f94` and sets the index (`0x43158f8c`) to −1. Stopped, the first request applies immediately. Playing, the pick only fills the ring. Current and next source pointers are `0x4316513c` and `0x43165140`. The ring's method table is `0x402a1bf8`. A ring request alone does not identify a manual pick.
2. At 1× the interrupt (`0x400d7b92`) runs six ticks per step. On tick 2 it peeks without consuming the request (`0x400d86d4`). The end test uses master length when set, otherwise pattern length, with a separate end-step check. At an end it stages the change (`0x400d87a0`), with pending start zero and flag `0x43165128` set.
3. At tick 0 (`0x400d87f8`) the global step advances and wraps **before** application. For a staged change, the ring advances and stock switches the pattern and kit. Pattern zero or a stop flag takes a separate stop path. The start load (`0x400d8a9c`) resets the global position. Track starts and delay bits are calculated using the outgoing pattern's mode and speeds. Stock does not reduce those starts modulo each incoming track length. It stores the speed in use at `0x400d87fe` before switching. The first step of the new pattern lasts one step at the outgoing speed in both the stock and prototype traces.
4. In the 1× trace the track counter wrapped on the boundary. The next tick read the trig. Observing only the playing pattern pointer misses this distinction.

| State | Address |
| --- | --- |
| Playing and previous pattern | `0x4316501c`, `0x43165024` |
| Global step, tick within step | `0x43164f98`, `0x43164f9a` |
| Active and pending start | `0x43165038`, `0x43165040` |
| Next step and tick counter per track | `0x43164fe0`, `0x43164ff0` |
| Track starts, partial ticks, delay bits, countdowns | `0x43165066`, `0x43165086`, `0x431650a6`, `0x431650a8` |

## Historical DIRECT JUMP experiment

With two 16-step patterns at 120 BPM a stock pick at step 4 waited for 15 → 0. The prototype changed on 4 → 5. Track 1 read the new pattern's step 5. In PER TRACK, global 7 → 8 entered step 3 of a five-step track (8 modulo 5).

The [stress test](https://github.com/ElekLabs/digikit/blob/79071311a4030761153c022892cae48bf89d1f2a/runtime/platform/direct-jump/tests/direct-jump-stress.device.test.ts#L161-L176) counts track 1 reads between the pick and the first read of the destination. It skips a pick for the pattern already playing and omits a pick superseded before the target was read. The reported 138 samples at 120 and 255 BPM include unequal lengths, double speed and PER TRACK. In 123 samples the very next read was the destination. In 15 there was one intervening read. A pick between the boundary and its trig read could explain the extra read. The count alone cannot place a pick within a tick.

**[O]** This does not establish audio timing, chain or song behaviour, external sync, swing, other devices or the writer of the separate countdown at `0x431650dc`.
