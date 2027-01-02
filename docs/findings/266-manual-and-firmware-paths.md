# 266: the manuals' sound architecture against the firmware (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[D]** read once from the disassembly or a manual, **[O]** open. Nothing is **[V]**: no second agent has checked the image bytes. Static only:
no emulator, no device. Reader: `[[topology.node]]` of the chain files.

The manuals say what the maker means, the firmware what happens. A node or a line of the topology says which it rests on (`proof`). Where the two
differ, the firmware wins. Manuals: the user manuals of the Digitakt II (sections 4.1, 4.2), the Digitone II (4.1, 4.2) and the Syntakt (5.1 to 5.4).

## Read from the firmware after the manual named it **[D]**

- **Bit reduction** (DT2, DN2). The voice driver calls the block copy `0x1cdd8b` (DT2, at `0x1c6b21`) or `0xb8251b` (DN2, at `0x1c9459`) for each
  voice, right after the machines and before the gain and the overdrive. When the first word of its control block is above 0 it goes on to
  `0x1cddff` or `0xb8258f`, which scales that word by 127, reads a table and truncates the samples: a quantizer. **[O]** The store of the BR knob
  into that word was not traced (the DN2 unpack indexes a table with BR, `0x1c2c07` to `0x1c2c3d`).
- **The way past the compressor** (DT2, DN2). Both have the screen COMPRESSOR ROUTING (finding 211), and both master functions sum the 16 tracks
  apart by two masks that the frame unpack fills (DT2 `0x1c20ef`, DN2 `0x1c2038`). **[O]** Which mask is the compressor's was not traced.
- **Base-width filter of a Syntakt digital voice.** The stage `FUN_40002320` of the peer (the "pair stage" of finding 197) runs between the saturator
  `FUN_4000112c` and the filter loop. It takes two frequencies per voice from a table, by the record words `0x66`/`0x68` and `0xf4`/`0xf6`. The
  device has the knobs BASE and WDTH. **[O]** The words were not matched to the knobs.

## Where they differ: the firmware wins **[D]**

| Manual | Firmware |
| --- | --- |
| DT2: only SRR can run after the filter | SRR, OVR and BW Routing all gate a second call (finding 264); the FX page has SRR Routing and OVR Routing (finding 03, DT2 1.16). **[O]** the page of BW Routing was not checked |
| DN2: no way past the compressor | COMPRESSOR ROUTING, as above |
| DN2: no step between overdrive and SRR | a DC filter on every voice (finding 264) |

Findings 06 and 53 named the DN2 DC filter the amp envelope; finding 264 corrects this.

## From the manual only **[O]**

| Device | What |
| --- | --- |
| DT2 | pan before the track level; FROM USB enters after the master overdrive |
| DN2 | the sends leave after pan |
| ST | the analog voice (noise generator beside the analog one, overdrive, filter, amp, pan) and its sends; delay into reverb; the analog FX block (drive, filter, amp), what goes into it, its output to the main mix and back into the sends; the analog main mix |

The Syntakt's external inputs have no sends: the manual shows none, and the image has Input Level and In FX Routing but no input send parameter.
The loop from the FX block through the sends back into it is the one place where a line is marked `feedback`.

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
