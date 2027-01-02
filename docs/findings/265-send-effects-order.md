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

The external inputs enter the same driver: on DT2 the unpack makes a gain from each of the six In Send knobs (`0x255fee` to `0x255ff8`), and the
driver reads gains from that block (`0x2526f8` to `0x252714`, from `0x1c1a26`) before the chorus **[D]**. **[O]** Each gain was not followed to its
input and send bus, and the DN2 side of this was not traced; there the three lines from the input rest on the knobs' names.
