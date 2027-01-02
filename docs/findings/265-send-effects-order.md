# 265: the send effects: chorus into delay and reverb, delay into reverb (DT2 1.17, DN2 1.12)

Marks: **[D]** read once from the disassembly in the SHARC database. Nothing here is **[V]**: no second agent has checked the image bytes. Static only: no
emulator, no device. Reader: `[[topology.node]]` of the chain files.

The sends driver (`FUN_1c18a6` on DT2, `FUN_1c1738` on DN2) runs the three effects one after the other, and mixes the output of an earlier one into the
input of a later one **[D]**:

| Step | DT2 | DN2 |
| --- | --- | --- |
| chorus | call `0x1c1d3d` -> `0xb82680` | call `0x1c1be1` -> `0xb84d5c` |
| chorus output into the delay input, by Delay Send of the chorus | gain `0x2526e0`, loop `0x1c1d76` | gain `0x257a6c`, loop `0x1c1c1a` |
| delay | call `0x1c1db4` -> `0xb82150` | call `0x1c1c58` -> `0xb8482c` |
| chorus and delay outputs into the reverb input, by their Reverb Send | gains `0x2526e4` and `0x252654`, loop `0x1c1e20` | gains `0x257a70` and `0x257a20`, loop `0x1c1cc4` |
| reverb | call `0x1c1e6d` -> `0xb80fe0` | call `0x1c1d11` -> `0xb836bc` |

The gains come from the frame unpack (`FUN_1c2b24` on DT2, `FUN_1c2712` on DN2), which reads Delay Send and Reverb Send of the chorus and Reverb Send
of the delay at the frame offsets of their parameter descriptors (DT2 1762, 1764, 1780; DN2 2562, 2564, 2580). The driver squares each gain.

## The external inputs **[D]**

The sends driver pans the two input buffers (the frame driver's second argument) by Input L and R Pan and adds each into the three send
buses, by a gain of its own per side and bus. The unpack reads the In Send knobs from the frame; the driver squares each and ramps it.

| In Send | Frame offset, DT2 / DN2 | Gain word DT2 / DN2 | Send bus, DT2 / DN2 |
| --- | --- | --- | --- |
| Chorus L, R | 1810, 1812 / 2610, 2612 | `0x252710`, `0x252714` / `0x257a9c`, `0x257aa0` | `0x254478` / `0x25b568` |
| Delay L, R | 1814, 1816 / 2614, 2616 | `0x252700`, `0x252704` / `0x257a8c`, `0x257a90` | `0x253e78` / `0x25af68` |
| Reverb L, R | 1818, 1820 / 2618, 2620 | `0x252708`, `0x25270c` / `0x257a94`, `0x257a98` | `0x254178` / `0x25b268` |

The first sample of each bus is written at `0x1c1b78` (chorus), `0x1c1be8` (reverb), `0x1c1bfc` (delay) on DT2 and at `0x1c1a1c`,
`0x1c1a8c`, `0x1c1aa0` on DN2, and the loop after it does the rest of the block. The delay and reverb buses are the input pointers of the
effect calls above (static pointer tables `0x2567e0` DT2, `0x25d6c8` DN2). So the lines from the inputs to the three effects are read from
the firmware on both devices.

**[C]** An earlier text here said that the DN2 side was not traced and that its lines rested on the knobs' names.
