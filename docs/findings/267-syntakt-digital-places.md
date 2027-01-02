# Syntakt 1.42: where an audio effect of ours can sit on the digital side, and what it costs

Marks: **[D]** read once from the image, or measured once in the emulator; **[O]** open; **[C]** corrects an earlier claim. Nothing is **[V]**: a
second agent has not checked the bytes. Static work, plus one stock emulator run that only read (a MAIN profile). No patch, no device.
Both CPUs share numeric addresses: every address below names its core. Context: [136](136-syntakt-peer-cpu.md),
[143](143-syntakt-analog-frame.md), [171](171-syntakt-peer-headroom.md), [197](197-syntakt-peer-voice-pre-amp.md), [198](198-syntakt-peer-heap.md).

## Result

| Place | Hook (a 6-byte `jsr`) | Audio of analog tracks there | Verdict |
| --- | --- | --- | --- |
| a. Send effect beside delay and reverb | MAIN `0x400a5046` | in the delay and reverb returns only (wet) | possible with conditions |
| b. Effect on the digital buses before the converter | MAIN `0x400a5046` | the same wet part; never the dry analog voice | possible with conditions |
| c1. Insert on a digital track, peer, after the voice and amp | peer `0x40000abc` | none | possible with conditions |
| c2. Insert on a digital track, MAIN, before level and pan | MAIN `0x4008f250` | none | possible with conditions |
| Effect on the dry sound of analog tracks, or "on the whole mix" | none digital | all of it is on the analog board | not before proof |
| Analog control frame, parameter block `0x800021b0` | | | not before proof |
| Calibration, FPGA, PIT1 (`0x400bcb4e`) | | | ruled out |

The conditions are time (below), free memory not yet proven on a device, and the care in "Risks".

- **[D]** There is no digital "whole mix". The analog voices come back from the board as input samples. MAIN sends them to delay, reverb and USB.
  Their dry sound never enters a buffer that goes to the converter's output slots.
- **[D]** None of the buffers at the four places holds control data. The control frame (`0x80003160`, 1000 bytes, MAIN) goes out on its own
  path (DSPI1, [143](143-syntakt-analog-frame.md)).
- **What makes a place digital:** it reads and writes audio samples that only the converter, USB or a digital effect takes. A place is on the
  analog side when a write changes the control frame (`0x80003160`), the parameter block that the analog handlers read (`0x800021b0`), the
  buffers that feed the analog voices (`0x80004250`, `0x80004450`, `0x80004470`, `0x80003548`, converter slots 0, 1, 4, 6), DSPI1 or a GPIO pin.

## 1. The path of one block

32 frames, 48 kHz, 1500 blocks a second. Lane = one mono buffer of 32 Q31 words (`0x80` bytes). Bus = 32 interleaved L, R pairs in Q31.

| Step | Core, address | Buffer | Writer | Reader |
| --- | --- | --- | --- | --- |
| voice, filter, amp of tracks 1 to 8 | peer | 8 lanes `0x80003840 + 0x80*v` | peer audio interrupt `0x40000934` (vector 96) | peer eDMA ch 47 to window `+0x1b0` |
| transfer | MAIN | 8 lanes `0x80003d50 + 0x80*v` | MAIN eDMA ch 47, started by the tick | mixer |
| converter input | MAIN | 8 words a frame, ring `0x80001800` | converter (ADC) | `0x400962ac` |
| input lanes | MAIN | 8 lanes `0x80003950..0x80003d4f`: analog tracks 9 to 12, then input L/R (`0x80003b50`, `0x80003bd0`) and two more (`0x80003c50`, `0x80003cd0`) | `0x400962ac`, then `0x4008ee86` | mixer |
| delay input, then reverb input | MAIN | bus `0x8000dbd0` | `0x4008f0b6`, `0x4008f024` | delay `0x40096908`, reverb `0x40096eb4` |
| delay, reverb output | MAIN | buses `0x8000dcd0`, `0x8000ddd0`; left channels copied to lanes `0x80004150`, `0x800041d0` | `0x40096908`, `0x40096eb4`, `0x4008f22c` | mixer |
| two stereo mixes | MAIN | buses `0x8000dad0` (ROUT word 0) and `0x8000dfd0` (ROUT word not 0) | `0x4008ef8c`, then a gain of 10 or 8 (`0x4008ef42`) | end of the mixer |
| converter output | MAIN | ring `0x80000000`, two halves of 32 frames x 8 words, 24-bit right-aligned | `0x4008eecc` (all 8 slots), then the mixer (slots 7, 2 from `dad0`; 5, 3 from `dfd0`) | eDMA ch 54 to SSI1 |
| USB (Overbridge) | MAIN | `0x80004760`, 32 frames x 20 words | mixer and `0x400962ac` | `0x40119fda` |

- **[D]** The mixer is `FUN_4008f242` (MAIN). Its one caller is the audio tick `vector_191_handler` `0x400a38ce`, at `0x400a5046`. The tick is
  forced by the converter DMA interrupt `0x400a2058`. The Ghidra dump stops at `0x4008fcd2` (an instruction it does not decode); the function
  ends at `0x4008ff30`.
- **[D]** Converter slots 0, 1, 4, 6 are built by `0x40096360` into `0x80003548` from lanes that the analog machine handlers write. They feed
  the analog voices. Never a place of ours.
- **[D]** Level, pan and sends are per-track words of the parameter block (record index = halfword index - 14 - 71*track): 45 Delay Send, 46
  Reverb Send, 47 Pan, 49 ROUT. The effect and input words are those of the FX track's record. The delay takes record words from `0x11`, the
  reverb from `0x1b`, which fixes which function is which.
- **[D]** After the two mixes the mixer applies the level gain to the digital lanes **in place** and copies them to USB words 2 to 9. So after
  the mixer returns, lanes `0x80003d50` hold the post-level signal.
- **[D]** Delay memory: 4 MiB ring at `0x4fc00000` (the uncached alias of `0x47c00000`), by DMA. Reverb lines: `0x4d570000` and `0x4d600000`,
  by DMA.
- **[O]** Which of the two mixes enters the analog FX block. The default ROUT word is `0x100`, so a default track is in `dfd0`, slots 5 and 3
  (the slots [136](136-syntakt-peer-cpu.md) calls main left and right). Both are plain audio, so no verdict changes.
- **[O]** [136](136-syntakt-peer-cpu.md) saw slots 3 and 5 equal to USB words 1 and 0. The code read here fills USB words 0 and 1 from input
  lanes (bus `0x8000ded0`, times 8), not from `dfd0`. Not explained.

### The sends, from the image **[D]**

- The external inputs have a Delay Send and a Reverb Send: parameter rows 129 and 130 of the MAIN table at `0x4022d83c`; the mixer reads record
  words `0x26` and `0x28`. **[C]** This corrects "the external inputs have no sends" of the topology work (finding 266, not on main).
- The delay output goes into the reverb input by the delay's Reverb Send (record word `0x17`, read at `0x4008f8d2`).
- The analog tracks' input lanes go into the delay and reverb inputs. Lanes `0x80003c50` and `0x80003cd0` take the FX track's level, pan and
  sends (words `0x3f` to `0x42`): they are the return of the analog FX block.

## 2. The candidate places

Every hook below replaces one `jsr.l` (`4eb9` + address) by a `jsr` to a wrapper that calls the stock function with the same arguments. With
nothing loaded the wrapper jumps to the stock function: every buffer is the firmware's own, bit for bit; the only change is a few instructions
of time. The wrapper saves what it uses, sets its own `MACSR` and puts it back, and leaves the accumulators empty.

### a and b: after the mixer (MAIN `0x400a5046`, `jsr 0x4008f242`)

- Arguments on the stack: the ring half to fill (`0x80000000 + (half << 10)`), a word of the tick, the parameter working copy.
- After the stock call: converter words 5, 3, 7, 2 of the half are final (24-bit in 32, so the effect saturates to 24 bits); digital lanes
  `0x80003d50` hold the post-level signal of each track; delay and reverb outputs are in `0x8000dcd0`, `0x8000ddd0`.
- A send effect: sum lanes with send amounts of ours (there is no third send in the stock parameters), run, add into the pairs. Same block, no
  added delay. The input lanes (external input, analog tracks) can be read as a source too.
- A bus effect: process one or both pairs in place. A loop or beat repeat of "what goes to the FX block" is this with a buffer of our own, on
  the pair that the open point above settles. The delay's ring is not needed, and the delay writes it every block.
- USB: the per-track words are written before, so they do not hold the effect. The main words 0 and 1 come from the converter input (**[O]**
  above).
- Not a hook inside the mixer: the calls that build `dad0` and `dfd0` are 2-byte `jsr (An)`. `0x4008f9d6` (`jsr 0x4009687a`, after delay and
  reverb) is a 6-byte call if a place before the mixes is needed.

### c1: peer insert (peer `0x40000abc`, `jsr 0x4000168e`, the amp)

- Arguments: lane base `0x80003840`, the voice records `0x80003c40`, start and release masks, one more word. Call the stock amp, then process lane
  `v` for each track with an insert.
- SHOT's machine stage already sits on the call at `0x40000a34`. Before filter or amp, an insert can go on the calls at `0x40000a5a` and
  `0x40000abc`.
- The peer image holds no code that touches the control frame; its audio interrupt touches neither DSPI1 nor GPIO
  ([143](143-syntakt-analog-frame.md)).

### c2: MAIN insert (MAIN `0x4008f250`, `jsr 0x4009748c`, the first call of the mixer)

- The tick has the peer's lanes by then (the same DMA channel is reprogrammed later for the outgoing frame). Process lanes `0x80003d50..0x8000414f`
  only: below are the input lanes, above are the delay and reverb lanes. Level, pan, sends and USB all follow.
- `0x4009748c` only sets up DMA and does not read the lanes, so our work can run before or after it.

### Leads that the image settles **[D]**

- A third send effect fed by tracks and the external input, in MAIN's audio interrupt: the buffers and a hook exist (place a).
- A loop of the digital sound before the analog drive: the buffer is audio only (place b). Which pair it is: **[O]**.
- A digital drive on digital tracks only: c1 or c2. The stock peer already has one saturator per voice (finding 197).
- A compressor through the control voltages of the VCAs: not a digital place. Which frame words are those VCAs is not known: **[O]**.

## 3. Room

A block is 176,000 core cycles at 264 MHz. The emulator counts instructions, not cycles. At CPI 1.39 (`devices/cycle-factors.json`, measured for
the DT2 and DN2 MAIN programs, not the Syntakt) that is 126,600 instructions.

### MAIN

- **[D]** Stock, no module, emulator in `link` mode, cold boot, window of 200,000,000 instructions (1580 blocks), `cf.profile` with every
  instruction: **69,400 a block** with the transport stopped, **72,100** with the factory pattern playing. The rest is the idle loop at
  `0x4008288e`. This is all of MAIN, not only the tick.
- In cycles: 55 to 57 % at CPI 1.39, 78 to 81 % at the high CPI 1.97. Waits for DMA and the serial buses are instant in the emulator, so the
  hardware is busier than this. **[O]** the real share.
- [136](136-syntakt-peer-cpu.md) says MAIN needs "about 117,000 instructions a frame" (a peer run, method not given). Not reproduced here.
- Free for us: about 54,000 instructions at CPI 1.39, about 17,000 at CPI 1.97 (`89,000 - 72,000`). One send or bus effect of 2,000 to 5,000 fits
  either way. Eight MAIN inserts of 1,000 each fit with little margin at the high CPI; eight of 3,000 do not. The effect costs are estimates.

### Peer

- **[D]** 86,200 a block idle, 87,100 with four notes ([171](171-syntakt-peer-headroom.md)); largest 93,700
  ([174](174-syntakt-peer-audio-continuity.md)). About 40,000 free in the 126,600 model.
- SHOT: 89,700 in a block with one note ([197](197-syntakt-peer-voice-pre-amp.md)). A newer voice cost of about 3,970 per voice with its host, and
  111,500 with eight voices, is measured on a branch not yet on main (finding 254): about 15,000 left.
- So one peer insert fits; eight inserts beside eight SHOT voices do not (15,000 / 8 is under 2,000 each, before any margin). At CPI 1.97 the peer
  has about 3,000 free idle, and none with SHOT playing, in this model. **[O]** the peer's clock and CPI.

### Memory for a delay line

- MAIN: our runtime's region `0x478c0000..0x47bf0000` (3.2 MiB, [138](138-syntakt-runtime-facts.md)); about 2.1 MB of it was free
  ([161](161-runtime-ram-budget.md)): 5.4 s of stereo 32-bit, or 10.9 s of stereo 16-bit. Take it from the module arena, not a fixed address.
  That stock code does not use it rests on a static scan only: no canary run on MAIN. **[O]**
- The stock heap (16 MiB at `0x444e48c0`) belongs to the firmware; its free room under load is not known. The delay ring is in use.
- Peer: the sample heap above `0x44203800`, 64,900,000 bytes ([198](198-syntakt-peer-heap.md)); an emulator canary showed no stock write there;
  hardware read-back **[O]**. The peer is the place with room for long buffers, and the place with the least time.

## 4. Running our effects here

- The DT2 and DN2 effects are SHARC code in float, 32 frames. The block size and rate are the same here. The code is not portable.
- SHOT's answer: one module, one manifest, one source per capability (`requires = { dsp = "sharc" }` or `"peer"`), a shared header for the
  data, common ColdFire code for parameters and pages, and one case table that tests both voices. Its peer voice is C with integer
  arithmetic only, position independent, loaded through the peer host, which takes float blocks back (about 900 instructions a block go to
  that round trip).
- An effect here would be **Q31 C with the EMAC** (`mac.l`, `movclr`), on either CPU: both are the same ColdFire core, so one kernel source can
  build for MAIN and peer. Use Q31 at the interface, not float.
- What does not exist yet: an effect ABI on either ColdFire, a loader path for MAIN audio code from a module, and send amounts of ours on this
  device. Shared with the SHARC builds: parameters, pages, saved values, and a reference model with test vectors.

## Risks

- **The worst case is a late tick.** MAIN's tick also builds the analog control frame (`0x400a538a`, after the mixer). An effect that overruns
  the block delays or drops that frame and the audio of all outputs, the feed of the analog voices included. The image shows nothing that puts
  the board in a safe state then. So a MAIN effect needs a measured budget and a way to drop itself.
- A wrong address or length: `0x80003548` (analog voice feed) starts right after the control frame, and the analog handler buffers
  (`0x80004250`) follow the reverb lane. A loop must stop at lane 8, and write no slot but 2, 3, 5, 7.
- On the peer a late block is an audio gap and a late block for MAIN. No analog path.

## The control voltages: what a proof would need

Nothing of this allows a write. It lists what is known from the image ([143](143-syntakt-analog-frame.md) for the frame).

| Question | The image says | Mark |
| --- | --- | --- |
| Which words are voltages, which switches | DAC halfwords of the drum voices (`+0x24`, `+0x2c`, `+0x34`), the FX block (`+0x08`, `+0x12`, `+0x46`, `+0x48`), 40 halfwords at `+0x298`; switch bits at `+0xa0..+0xa5`; 8-byte and 32-byte serial commands; six calibration words at `+0x3d8`. Which output each drives is not in the image | **[D]**, outputs **[O]** |
| Range and clamp | `0x40090442` clamps the four FX halfwords to `0xffff` at the top; other handlers were not read for their ranges | **[D]**, **[O]** |
| How fast they change | written once a block (1500 Hz). A limit on the step was not looked for | **[O]** |
| At start | `0x400a29ce` zeroes the frame and writes idle values (`0x4000`, serial values `0x80`/`0x7f`) | **[D]** |
| At a project load | not read | **[O]** |
| When MAIN stops sending | each block is one DMA transfer that MAIN starts; no stock write to a watchdog was found by a search for its addresses, and no safe frame on a fault. The last values probably stay on the board | **[O]** |
| What the circuit bears | **the image cannot answer this**: it needs the schematic, the parts and measurements on a board. An emulator run proves nothing about physical safety | |

A proof would have to name every output that we write, take the firmware's own range and rate per output as the limit (read from each handler
and from frames logged on a running device), show what the board does on silence and on garbage, and then rest on the circuit.

## Open, with the cheapest emulator experiment for each (none was run)

1. Which mix enters the FX block: set ROUT of one track each way, trig it, read the slots of the ring half in both cases.
2. USB words 0 and 1: read `0x80004760` and the input ring `0x80001800` while a digital track plays.
3. MAIN time: run `tools/coldfire/cf_cpi.py` on a Syntakt playing scenario for a CPI of its own. The real clock and DMA waits need the device
   (MAIN stamps `DTIM2` each block; a read is enough).
4. Hooks: with an empty wrapper on each of the four calls, compare the converter PCM of a run with stock, and count the added instructions.
5. Insert cost: a dummy kernel of known length on the peer, `cf.profile {core: "peer"}` with eight SHOT voices.
6. MAIN free memory: the canary run of [138](138-syntakt-runtime-facts.md) (`regions.py confirm` on st).
7. Frame words: log `0x80003160` per block over boot, a project load and a forced halt. It shows what MAIN sends, not what the board does.

## Method

Disassembly and decompilation of MAIN section 3 and peer section 7 (both loaded at `0x40000400`); `cfdis` of the emulator's ColdFire crate
where Ghidra stops. MAIN profile:

```sh
D=out/runs/st-main-profile
mise run emu:serve -- firmware/Syntakt_OS1.42.syx --run-dir $D
mise run emu:ctl -- --run-dir $D step 1000000000
mise run emu:ctl -- --run-dir $D call cf.profile enable=true core='"main"' interval=1
mise run emu:ctl -- --run-dir $D step 200000000     # 1580 blocks (status.audio frames)
mise run emu:ctl -- --run-dir $D call cf.profile    # busy = run_fast + step_once; idle_skip is the rest
```

For the playing figure: `tap 37`, `step 200000000`, then enable and measure again.
