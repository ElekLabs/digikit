# 214: Syntakt 1.42, start-up and restart of both ColdFire CPUs

Image `st-1.42` (OS 1.42): section 2 (bootstrap), section 3 (MAIN, base 0x40000400), section 6 and 7 (peer), RM MCF54418 (`out/refs/MCF54418RM`). Read statically; no emulator and no device was used. Two readers: the first read the whole life cycle (what the bootstrap, MAIN's boot thread and the peer start do, and how our restart differs from stock); the second re-read the first one's claims in the image bytes. Marks: **[V]** both readers agree from the bytes, **[D]** read once or from the manual only, **[O]** open, **[C]** corrects an earlier claim. Context: [01](01-container-and-patching.md), [117](117-boot-screens-stock-intro.md), [136](136-syntakt-peer-cpu.md), [146](146-syntakt-os-upgrade-receiver.md), [152](152-syntakt-bootstrap-main-stage.md), [179](179-syntakt-block-clock.md). The incident that asked the question: [216](216-syntakt-restart-freeze-18-dec.md).

## Result

- **[C]** The bootstrap (section 2 file) runs at **file offset 0 = 0x800003fc**, not 0x800003ec. **[V]** Check by this writer, from the bytes of `out/sections/st-1.42/section_2_DSP.bin`: the reset PC word 0x80000f0e is the first instruction after an `rts` only at base 0x800003fc (file offset 0xb12, an `rts` at 0xb10; at 0x800003ec the word before it is not an `rts`); of the 89 absolute `jsr` operands that point into the file, 70 land right after an `rts` at 0x800003fc and 2 at 0x800003ec. The second reader found the same from the vector-table fill, the `rte` stub and the SRAM block 0x80007ae0..0x80007c36. Every bootstrap address in [152](152-syntakt-bootstrap-main-stage.md), [159](159-syntakt-inplace-unpack-bound.md) and [70](70-syntakt-1-42.md) is 0x10 low; they are corrected in place. File offsets stay right. `boot_load` of `devices/syntakt.toml` (read by `tools/firmware/aplib_check.py`) still says 0x800003ec **[O]** (not changed in this docs step).
- **[V]** The bootstrap touches neither the eMMC (no eSDHC register 0xFC0CC000 in section 2) nor the peer on any reachable path, and draws its logo before it stages MAIN. A routine at 0x800046ce (eDMA channel 29 and the DSPI2 slave setup, the peer link) has no caller **[D]**.
- **[V]** If the bootstrap's key scan gets no answer from the panel, it sets flag bits 0x60 (0x80000c5c) and still draws and still starts MAIN. MAIN's boot thread reads bit 0x40 as "reduced boot": no panel UART init, no NOR directory and arena step, no main-OS (UI) task, no USB/MIDI table init, no UI-side audio run flags; bit 0x20 selects the console role. Audio init (SSI1 and the eDMA rings) and the peer thread still run. The firmware never says why 0x40 is skipped in each place; the link from a silent panel to this mode is read from the code, not observed **[D]**.
- **[V]** No watchdog register is referenced in sections 2 or 3 ([152](152-syntakt-bootstrap-main-stage.md)): any hang is permanent.
- **[V]** Every stock software reset is the same few instructions as ours. None of them stops the codec, the audio DMA, the peer, the display, the panel or USB first (the power-loss handler does, see g).

## 1. The bootstrap (runs after every reset, including a software reset)

Header: length 0x7836, SP 0x80010000, PC word 0x80000f0e (a function start at base 0x800003fc **[V]**). Order **[V]** for the main path:

1. The entry sets pin and PLL registers and spins on the PLL status bit 4 (loop 0x80000f5c..0x80000f66, no counter). It then copies the SRAM routines 0x80007ae0..0x80007c36 to 0x8000f000, clears bss, fills the vector table with a stub and jumps by boot mode (mode 1 = normal, 0x80001006).
2. Crossbar, cache, pin assignments, flash init of the NOR on DSPI0.
3. DDR controller init, then a bounded poll (1000 x 1 us, 0x800008a2); on failure MAIN is not loaded.
4. The FPGA bitstream (section 1) is unpacked and clocked in over DSPI1: the program pin is pulsed, INIT is polled 100 x 1 us, DONE 100000 x 1 us. Errors are only recorded; boot goes on.
5. The panel UART8 is initialised. After a software reset (RCM.RSR bit 5) the bootstrap waits 100000 us first (0x80000b92..0x80000baa), then sends 12 null bytes (a resync of a half-sent record; 0x80000bb6..0x80000be6).
6. The key scan (request 0x60 0x01) reads six banks with a timeout of 0x2711 x 10 us (about 100 ms) per byte. A timeout returns -1 and sets flags 0x60 (see Result); the startup menu is skipped.
7. If RSR bit 5 is set and the word at 0x48000000 equals the magic, flags bit 0x20 (console mode) is set. Our restart and the stock helper clear that word before the reset, so it is not set.
8. The logo and version are drawn (calls at 0x80000ccc and 0x80000cd4), unconditionally after the key scan.
9. MAIN is staged: packed MAIN from NOR to 0x40200000 (0x80000590, called at 0x8000101a), unpacked in place to 0x40000400 by the depacker (no bound, [152](152-syntakt-bootstrap-main-stage.md)), and entered with the flags word on the stack.

Waits with no counter, all on a peripheral's own flag: the PLL lock; PIT0 (0x8000067c); DSPI0 SR (about 20 sites); DSPI1 SR; UART8 and UART9 TXRDY (the panel UART has no CTS flow control, so the transmit wait cannot depend on the panel); the depacker; six `bra .` stops in the upgrade and failure paths; a RAM flag wait in the menu. **[C]** The first reader's claim that the PLL lock was the only unbounded wait was incomplete; the PLL poll is at 0x80000f5c, not 0x80000f4c. The bootstrap never touches GPIO B6 (the one edit of port B direction clears bit 5, the FPGA DONE input).

## 2. MAIN, from entry to the UI

Entry 0x400004e8: stores the flags word, sets SP 0x48000000, installs the power-fail vectors, copies the init tables to SRAM, clears bss (0x4033a000..0x45566490, so no old state survives except what lives above it: the DMA ring, sample and arena buffers) and runs the C runtime, whose boot thread is FUN_40082578 **[D]**. In order (steps marked * are skipped in reduced boot):

1. GPIO and FlexBus setup: CS0 window 0x10000000 (the peer window, auto-acknowledge, so a dead peer cannot stall a bus cycle), CS1.
2. Static constructors, the timer callback list.
3. * Panel UART init and MAIN's first panel traffic: four bytes 0x60, 0x00, 0xB7, 0xFF (not display data; nothing waits for an answer).
4. The eMMC init (see 4).
5. * The NOR directory (section 1 for the FPGA), the power-loss writer and the FPGA callbacks registered, the arena (project and card state) read.
6. Tasks, the audio init (SSI1 and the eDMA rings), the EXT_CSD and capacity read, the sample slots built from the card.
7. The peer thread, the 0x40083288 thread and the chunk sender created and started (see 3).
8. * The UI task. A status word shows "DSP BOOT FAILURE (TIMEOUT/CF/DSP/BUF)" instead of blocking when the peer fails.

## 3. How MAIN starts the peer

The peer is a second MCF5441x that boots over its serial-boot facility from MAIN's DSPI2 slave (eDMA channel 29), so it must be reset at every boot. The peer thread (0x40082c04) **[V code, wiring D]**:

1. Reads the section 6 and 7 streams from NOR into RAM (limit: length + 5 <= 0x60000, else status 3).
2. Pulls GPIO B6 low (0x40082dc0), makes it an output (0x40082dc8), waits 1000 us (0x401162f8), arms the DMA, releases B6 (0x40082e70). That B6 is the peer's reset line is inferred from the protocol and the 1 ms pulse **[D]**; B6 is used nowhere else.
3. A poll callback (0x400828cc) counts: 19 polls without progress give status 2 (TIMEOUT); any other nonzero status re-posts the peer thread up to twice (a new B6 pulse and a new stream), then only logs.

So a silent peer ends in a failure screen, never in a hang **[V]**. Whether MAIN's RCR also resets the peer through RSTOUT cannot be told from the image **[O]** (the RM says RSTOUT is asserted for at least 512 FB_CLK on every reset including SOFTRST). Between a MAIN reset and the B6 pulse the peer keeps running its old image, but it advances only on doorbell edges (MAIN's A4 is an input after reset) **[D]**. Our `core/peer-image` hook runs before the B6 pulse and before the poll callback exists, so it cannot make the stock timeout fail **[D]**.

## 4. The eMMC at boot and at a restart

- **[V]** Init (FUN_4010ebea): CMD0, then CMD1 (argument 0x40ff8000) every 1 ms until OCR bit 31, with no iteration limit (0x4010ed88..0x4010edaa; only a command error leaves it); a poll on PRSSTAT bits 0 and 1 with no limit (0x4010ed16), the INITA wait (0x4010ed32), DAT0 polls after CMD6 (0x4010ee7c, 0x4010eee6, 0x4010f006), and every command waits on a semaphore with no timeout (0x4010eb62), so a lost eSDHC interrupt is a permanent hang. Bounded: the DMA-done poll (20 x 1 ms), the pin test (10 tries). No CMD13, no RST_n pulse, no power cycle, no cache enable at boot.
- **[V]** Stock block write (FUN_4010f7f8): CMD23 with the reliable-write bit, CMD25, three semaphore pends, no CMD13 and no DAT0 poll. **[D]** The eSDHC covers write busy: the Transfer Complete flag of a write is raised when the card releases write-busy of the last block (RM, PRSSTAT.DLA and IRQSTAT.TC). Internal housekeeping after the busy release is not covered. Our `card_busy` tests the same controller bits (PRSSTAT bits 0 to 2).
- **[V]** Stock resets that follow card writes: the OS upgrade waits 3 s (delay at 0x4011abb0) with tasks alive, drains the console, clears 0x48000000, writes RCR at 0x4011ac0c; the power-loss writer writes the arena in 0x8000-byte chunks, sends CMD0 with argument 0xF0F0F0F0 (go pre-idle), waits for its completion flag with no limit (0x400bd40c), spins, clears 0x48000000 and writes RCR (0x400bd470); the self-test, exception and FPGA-failure paths reset at once (RCR writes at 0x40001e30, 0x4000593e, 0x400815ce, 0x4008162c, 0x400bce50, 0x4011ac0c).
- Our restart (before this branch) saved the working state, masked interrupts, re-checked `card_busy`, drained the UART (bounded, 200000 polls; stock is unbounded) and reset at once after the last transfer-complete: no 3 s settle and no pre-idle. This branch adds a bounded settle (c9c34cc304) and a restart note (f8758f4231), see [216](216-syntakt-restart-freeze-18-dec.md).

## 5. Teardown and what a reset leaves running (g)

**[C]** The first reader said stock stops nothing before any reset; **right for the restart paths, wrong for power loss.** The power-fail handler (0x40001d88..0x40001f2a) masks all three interrupt controllers, clears the SSI1 TE and RE bits (0x40001e70..0x40001e7a), sets every GPIO assignment and direction to input (0x40001e82..0x40001f16) and only then runs the arena writer; its power-good branch (0x40001e2e) resets directly. A chip reset resets all MAIN peripherals (eDMA, SSI, DSPI, eSDHC, USB, UARTs); external chips are untouched unless wired to RSTOUT (unknown): the peer, the FPGA (keeps its configuration until the bootstrap pulses its program pin), the panel MCU (keeps its last frame and ignores MAIN) and the eMMC keep their state **[D]**.

## 6. The panel MCU

- **[V]** It owns display, keys and LEDs; everything goes over UART8 (0xEC070000) as byte records, 156250 baud, 8N1, no CTS (UMR2 0x07 in the bootstrap 0x800009e2 and MAIN 0x400027fc). One display frame of 1 KB takes about 66 ms of line time.
- **[O]** No reset pin or reset command for the panel MCU was found. The bootstrap's sequence (100 ms delay, UART init, 12 null bytes, key scan) is all that addresses it; MAIN sends four bytes and waits for nothing. A GPIO that resets it cannot be ruled out; a schematic is needed.
- **[D]** It can stay stuck through a soft reset: nothing in either reset path touches it. A stuck panel gives a frozen picture (it keeps its last frame and ignores records), dead keys, and on a power cycle it goes black only if it also comes up without being drawn to.
- **[D]** A stuck panel does not by itself block USB or the UI task: UART8 transmit is not flow controlled, the 1 KB transmit queue (FUN_40002684) drains by DMA at the line rate, receive is interrupt driven. It blocks indirectly, through the reduced boot above.

## 7. Who makes the sound when MAIN is stuck

- **[V]** The converter clock is external: SSI1 is a slave for bit clock and frame sync (TCR 0x83 at 0x40000fa4, [179](179-syntakt-block-clock.md)); MAIN generates none. Who is the master (FPGA or codec) is **[O]**.
- **[V]** MAIN feeds SSI1 TX with an eDMA ring: channel 54, source 0x80000000, 0x800 bytes, destination SSI1_TX0, source and destination adjusted back by 0x800 at the end of the major loop, CSR 6 (half and major interrupt, no stop). It loops by itself with no CPU. One pass is 32 frames of 8 words, so a frozen ring repeats at the block rate (1500 Hz, [179](179-syntakt-block-clock.md)): a buzz, not a rhythm.
- **[D]** The peer renders only on MAIN's doorbell edge and writes into MAIN's window; it has no SSI and no path to the converter ([136](136-syntakt-peer-cpu.md)). It does not repeat sound by itself.
- **[D]** Noise with a frozen CPU and unreset peripherals therefore comes from the DMA ring repeating its last 0x800 bytes. After a real reset eDMA and SSI1 are reset and the ring is silent until MAIN's audio init (also in reduced boot); what the converter or FPGA outputs in between is **[O]**. In reduced boot the engine run flags (0x43bdd4c4, 0x43bdd4c8, set by FUN_400a3778) are not set while the tick still runs **[D]**.

## 8. What a short power-off with USB connected keeps alive

**[O]** The image shows nothing about a power domain, only the power-fail input (PPDSDR_C bit 2, EPORT IRQ2, 0x40001dae) and the hold-up path. Whether VBUS back-feeds the MCU or the panel MCU stays powered is a board question (schematic or a scope on the rails).

## Corrections to existing findings

- **152**: the load address and every bootstrap address derived from it are 0x10 low (corrected in place). The open item "who draws the logo" is answered: the bootstrap, unconditionally, before MAIN is staged.
- **159**: the `--base` of `depack_check` is 0x800003fc (corrected in place); `aplib_check` reads `boot_load` from `devices/syntakt.toml`, which still carries 0x800003ec **[O]**.
- **70**: the load address and the 0x80001066 reference (corrected in place).
- **138** (open items): "the bootstrap's own key reads" are now read (request 0x60 0x01, 100 ms per byte, failure sets 0x60); the bootstrap re-initialises the DDR controller on every boot and compares 0x48000000 with the magic afterwards, so that word survives; the rest of DDR is not proved **[D]**.
- **179** is consistent; SSI1 slave and the ring were re-read.
- **117** (DT2 and DN2 only) does not conflict: the bootstrap draws its logo whatever the key scan says. The Syntakt picture behaviour was not measured **[O]**.
