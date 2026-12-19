# 216: a Syntakt that did not come back from a restart (18 December)

Incident record, with the analysis of the first reader and the second ([214](214-syntakt-start-and-restart.md) has the image reading it rests on). Status **[O]**: the cause is not found. Marks as in 214.

## What happened (as reported, real Syntakt, OS 1.42 with the digikit runtime)

1. A firmware flash had just installed the new runtime (its first boot refused the two old modules, so no module or service was live). `mise run transfer` then wrote the new services and modules (about 250 KB, each verified) and sent a software restart through the runtime (no restart note existed yet; the restart flushed settings and the working state).
2. Nothing answered over USB for at least 3 minutes after the restart. The user had been pressing keys around then (the timing against the restart is not known): the sequencer picture stayed on the display, the keys did nothing, and noise came from the output.
3. A short power-off with USB still connected gave a black screen and noise again.
4. Unplugged for 30 s, the device started normally.

Restarts at other times worked. Why this one failed is unexplained **[O]**.

## What was ruled out

- **Emulator, four scenarios** (SHOT on eight tracks and eight pool samples loading at boot, 75 s emulated, a probe every few ms; the scratch test is not in the repository): idle playing; key and encoder mashing; the same with the wave page; and a software restart through `dk.restart` first, then the same. In all four the device kept answering (probe latency at most 9.2 ms), all eight loads completed, and the block heartbeat ran at 1.3 to 1.5 kHz. No freeze, no stuck load. The restart's UART drain is bounded (200000 polls) and the restart returned **[D]**. Cause 5 below (a silent peer) is excluded as a hang by the code ([214](214-syntakt-start-and-restart.md) 3).
- A stall of MAIN's eSDHC after the interrupt mask would need a bus cycle that never ends; there is no evidence for it.

## Ranked causes (from the image; none observed)

1. **The panel MCU did not answer the key scan, so MAIN started in reduced boot, and the panel also ignored the logo.** One cause fits all four signs: picture stays (panel stuck), keys dead (no panel UART, no UI task), no USB for 3 minutes (the USB and MIDI table init is skipped), noise (audio init and tick run, the engine run flags do not, and the DMA ring repeats its last 0x800 bytes). Fits the power-cycle case if the panel MCU stays half alive with USB connected, and the 30 s case (panel power gone). Against: why a panel answers normally after other restarts and fails after card writes is open. Split: one logged byte of the key scan result or the flags word (stored at 0x4029a778, readable by peek), or whether USB MIDI answers at all in this state. **[D]**
2. **The bootstrap hung at the PLL lock poll (0x80000f5c)** after a marginal rail. Fits the black screen after a short power-off with USB; weak for the soft restart (the PLL was locked before). Nothing reads out. **[D]**
3. **The eMMC init wedged in MAIN's boot** (CMD1 busy, DAT0 wait, a lost interrupt) because the card was still busy after the writes (stock waits 3 s after an upgrade write and sends a pre-idle after power-loss writes; ours reset at once). The real unbounded waits exist, but they come after the bootstrap logo, so a frozen sequencer picture fits only if the panel ignores records (then see 1). **[D]**
4. **The CPU stopped before the reset took effect**, interrupts masked and DMA running: the only reading that replays the ring without the panel. No evidence. **[O]**
5. A peer silent or still running the old image: excluded as a hang (a failure screen and two retries).

The cheapest next observation is on a good restart: does the bootstrap logo appear? If yes, a frozen sequencer picture needs 1, 2 or a reset that never happened.

## What this branch added

- **Restart note** (f8758f4231): before every restart the core marks the selection record (reason in its flags; first built as a `dk/restart` settings key, moved into the record on 2026-12-19 so a restart adds no settings write); the next boot reads RCM.RSR and logs `RESTART_SETTLED` (kind 79): warn when the boot began with a power-on reset only, info after a software reset, info with outcome unknown otherwise. The emulator models RSR (0x08 cold start, 0x20 after a guest reset; db7590be95 also in the DSP-less path). Next time the log says whether the restart took effect, which splits cause 4 from the rest.
- **A bounded card settle before the reset** (c9c34cc304): after the last write, tasks running and before the interrupt mask, up to 500 ms in 1 ms polls until the card is idle (no transfer in flight, DAT0 high in the eSDHC present-state register); it ends at once on an idle card and never fails. No CMD13 (it would race the firmware's driver). This answers cause 3 only.
- `boot-restart.device.test.ts` now also runs on the Syntakt.

Not added: a pre-idle command, a 3 s wait, a reset of the panel MCU (no pin known).
