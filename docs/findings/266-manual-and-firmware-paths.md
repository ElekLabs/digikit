# 266: the manuals' sound architecture against the firmware (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[D]** read once from the disassembly or a manual, **[O]** open. Nothing is **[V]**: no second agent has checked the image bytes. Static only:
no emulator, no device. Reader: `[[topology.node]]` of the chain files.

The manuals say what the maker means, the firmware what happens. A node or a line of the topology says which it rests on (`proof`). Where the two
differ, the firmware wins. Manuals: the user manuals of the Digitakt II (sections 4.1, 4.2), the Digitone II (4.1, 4.2) and the Syntakt (5.1 to 5.4).

## Read from the firmware after the manual named it **[D]**

- **Bit reduction** (DT2, DN2). The voice driver calls the block copy `0x1cdd8b` (DT2, at `0x1c6b21`) or `0xb8251b` (DN2, at `0x1c9459`) for each
  voice, right after the machines and before the gain and the overdrive. When the first word of its control block is above 0 it goes on to
  `0x1cddff` or `0xb8258f`, which scales that word by 127, reads a table and truncates the samples: a quantizer. The word is the BR knob
  (finding 264). **[C]** The DN2 table lookup at `0x1c2c07` to `0x1c2c3d` is not indexed by BR: it reads another frame word.
- **The way past the compressor** (DT2, DN2). Both have the screen COMPRESSOR ROUTING (finding 211). The frame unpack splits the frame word at
  offset 212 on both devices (DT2 `0x2559b0`, DN2 `0x25c560`): the low half has one bit per track, the high half bits 0 to 2 for input L,
  input R and the FX return (the cells of page 2 of the screen). The master function adds each source whose bit is set into the compressor's
  input and each other one into a second bus, which it adds to the compressor's output before the master overdrive:

  | | DT2 | DN2 |
  | --- | --- | --- |
  | track mask, route bits | `0x252538`, `0x25253c` | `0x257984`, `0x257988` |
  | into the compressor (bit set) | `0x254878` | `0x25b968` |
  | past it (bit clear) | `0x254a78` | `0x25bb68` |
  | compressor call | `0x1c220a` -> `0xb82d41` | `0x1c215c` -> `0xb8541d` |
  | the two added | from `0x1c2211` | from `0x1c2163` |
  | master overdrive | `0x1c2307` -> `0x1cb3d8` | `0x1c2224` -> `0x1cdc30` |

  The sources of the route bits are `0x254b78`, `0x254c78` and `0x254778` on DT2 and `0x25bc68`, `0x25bd68` and `0x25b868` on DN2. A track
  of the other mask (`0x252728` DT2, `0x257aa8` DN2) goes into neither. So the Digitone II has a way past the compressor, against its
  manual. **[O]** The ColdFire store of the screen's mask into frame offset 212 was not read.
- **Base-width filter of a Syntakt digital voice.** The stage `FUN_40002320` of the peer (the "pair stage" of finding 197) runs between the
  saturator `FUN_4000112c` and the filter loop, for two voices a call. It takes two table entries per voice, at the record word `0x66` and
  at the sum of the words `0x66` and `0x68` (`0x4000234e` to `0x40002368`; the second voice's `0xf4` and `0xf6` are the same words one record, `0x8e` bytes, on). The
  peer interrupt copies those words from the frame (`0x400009a0`, `0x400009a6`), where they are the parameters 37 BASE and 38 WDTH
  ([finding 173](173-syntakt-peer-frame-layout.md)). So the stage is the base-width filter.

## Where they differ: the firmware wins **[D]**

| Manual | Firmware |
| --- | --- |
| DT2: only SRR can run after the filter | SRR, OVR and BW Routing all gate a second call (finding 264); the FX page has SRR Routing and OVR Routing (finding 03, DT2 1.16). **[O]** the page of BW Routing was not checked |
| DN2: no way past the compressor (4.2.2) | COMPRESSOR ROUTING sends any track, input or the FX return past it, as above |
| DN2: no step between overdrive and SRR | a DC filter on every voice (finding 264) |

Findings 06 and 53 named the DN2 DC filter the amp envelope; finding 264 corrects this.

## From the manual only **[O]**

| Device | What |
| --- | --- |
| DT2 | pan before the track level; FROM USB enters after the master overdrive |
| DN2 | the sends leave after pan |
| ST | the analog voice (noise generator beside the analog one, overdrive, filter, amp, pan); the analog FX block (drive, filter, amp), what goes into it and its output to the main mix; the analog main mix |

**[C]** An earlier text here said that the Syntakt's external inputs have no sends, and counted delay into reverb, the analog tracks'
sends and the FX block's return into the sends as the manual's only. [Finding 267](267-syntakt-digital-places.md) reads all of them from
the image. The two lines from the FX block back into the sends are the places where a line is marked `feedback`. **[O]** Which of MAIN's
two mixes enters the analog FX block.

## Which function does a step **[D]**

`fn` on a node names the anchor at the address of the call above or of finding 264. It is not a cost: the same function can serve other steps
(the block biquad also runs in the reverb and the delay), and the cost groups of the chain file say whose the count is.

| Step | DT2 | DN2 |
| --- | --- | --- |
| bit reduction | no anchor | `dsp.stage.fn.held_sample` (`0xb8258f`: the anchor starts at the quantizer) |
| overdrive of a voice | `dsp.voice.fn.overdrive` | `dsp.voice.fn.shaper` |
| overdrive of the master | `dsp.voice.fn.overdrive` | **[C]** not the voices' function: the master calls `0x1cdc30`; its cost group no longer names the node |
| DC filter | | `dsp.voice.fn.first_order_process` |
| sample rate reduction | `dsp.stage.fn.held_sample` | `dsp.voice.fn.held_sample` |
| base-width filter | no anchor (`0x1ccbd8`) | `dsp.voice.fn.uy_process` |
| amp envelope | `dsp.stage.fn.gain_stage` | `dsp.voice.fn.gain_stage` |

Machines and filters have several functions, one per type: their cost groups list them. The Syntakt's nodes have no anchors yet.
