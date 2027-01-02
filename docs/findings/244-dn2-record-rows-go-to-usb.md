# Digitone II: every byte of the reply record's slot rows goes to USB

DN2 OS 1.12, static reading of the image bytes on 2027-01-01. Nothing was measured on a unit. It continues
[finding 31](31-dsp-link.md) (measured on OS 1.11) and [finding 88](88-dn2-reply-ownership.md).

## What is copied **[D]**

- The ColdFire copies the record at `0x400cf956` (called from the block interrupt, `0x40025e90`) to `0x800053a4`. Later in the same
  interrupt handler it calls `0x40003118`, which builds the USB packets: for each of the 32 samples it copies `0x38` bytes of
  another source and then the **whole** row of `0x54` bytes (`0x40003270` to `0x40003284`). No byte of a row is left out.
- The DSP packs a row at `0x1c26b2` to `0x1c26ec` as 28 channels of 24 bits, each pair as three halfwords. As the ColdFire reads
  the record, channel `c` is bytes `3c` to `3c + 2`, most significant byte first. The DSP address of ColdFire byte `b` of a row
  is `b ^ 1`.
- So there is no word in a row that the USB stream does not carry, and no moment at which the ColdFire could take words out
  without losing the samples that the DSP overwrote.

## The place that nobody hears **[D]**, audibility **[O]**

The least significant byte of a 24-bit sample is bits 0 to 7, below -138 dBFS. Channels 20 to 27 have these at ColdFire bytes
62, 65, 68, 71, 74, 77, 80 and 83 of a row. A message of 16 bytes fits in these bytes of two rows. The writer must keep the other
byte of the halfword.

## The diagnostic words of today's image **[D]**, effect **[O]**

`core/dsp-link` writes 32 words into every block, whatever else is in the image: bytes `+0x44` to `+0x4b` of rows 1 to 16
(`runtime/platform/dsp-link/src/dsp/dsp-link.inc`). In those 8 bytes are the low byte of channel 22, all of channels 23 and 24,
and the **most** significant byte of channel 25. So in 16 of the 32 samples of every block, channels 23 to 25 (effect send buses)
carry diagnostic values and not audio, also when nothing plays. A DN2 with today's flashed image should show this as a
loud buzz at the block rate (1.5 kHz) on those Overbridge returns. Not heard on a unit. No change is made here. The same place
argument applies to a fix: the low bytes hold 8 bytes per row, so 32 words need 16 rows.
