# 264: the order of a voice's chain: drive, reduction, filter, amp envelope (DT2 1.17, DN2 1.12)

Marks: **[D]** read once from the disassembly in the SHARC database, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: no second agent has checked the
image bytes. Static only: no emulator, no device. Reader: `[[topology.node]]` of the chain files.

## Order **[D]**

Both voice drivers (`FUN_1c642a` on DT2, `FUN_1c8ef1` on DN2, with their out-of-line parts) work on one buffer per voice, in this order:

| Step | DT2 call | DN2 call | Runs for a voice |
| --- | --- | --- | --- |
| saturator (overdrive) before the filter | `0x1c6c59` -> `0x1cb3d8` | `0x1c95c9` -> `0x1cdb56` | its routing word is 0 |
| held sample (sample rate reduction) before | `0x1c6c44` -> `0x1cdecb` | `0x1c95b4` -> `0xb8265b` | its routing word is 0 |
| block biquad (base-width) before | `0x1c6c2f` -> `0x1ccbd8` | `0x1c959f` -> `0xb81368` | its routing word is 0 |
| filter, by type | table at `0x8055c874`, e.g. `0x1c6ead` -> `0x1cdbb2` | `0x1c98af` -> `0xb82342` and three more | its type is not 0 |
| saturator after | `0x1c7387` | `0x1c9935` | the word is 1 |
| held sample after | `0x1c7372` | `0x1c9b8f` | the word is 1 |
| block biquad after | `0x1c735d` | `0x1c9b7a` | the word is 1 |
| amp envelope (gain and segment player, 44-byte record) | `0x1c6f29` -> `0x1cbb57` | `0x1c99cc` -> `0xb80345` | every voice |

- The amp envelope runs after the filter on both devices. The record of 11 words is the amp record of finding 223.
- The routing words are read as the knobs OVR Routing, SRR Routing and BW Routing, which default to 0 (descriptor default): finding 18 measured that routing 1 changes the
  sound with the filter closed. **[O]** the store of the knob into the word was not traced in the unpack.
- **[C]** Finding 06 ("Per-voice hook on DN2") and finding 53 call `0xb80c39` the amplitude envelope, before the filter. `0xb80c39` runs a one-pole recurrence per sample
  (`0xb809f2`) over the buffer; the envelope record (finding 115) is played by `0xb80345`, after the filter.
- **[O]** Where bit reduction runs on DT2. It has no node of its own.
