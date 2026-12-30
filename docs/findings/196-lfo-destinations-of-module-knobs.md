# 196. Which knobs of a module are LFO destinations (Digitakt II 1.17)

The MOD page's DEST list showed only TUNE, SAMPLE SLOT and SAMPLE BANK for a run-time machine; its own knobs were missing. Marks as in AGENTS.md.

## The list

- **[D]** `0x4003d9a2` (A0 = the result vector; arguments: the parameter set, a mask) makes the list. For each sound index 0 .. 0x46 it asks the parameter set for
  the code (virtual at `+0x50`) and takes the code when the row's mask holds every bit of the argument.
- **[D]** The row's mask is the long at `+0x24` of the 60-byte row in the table at `0x4020f59c`, read by `0x400da688`. The bound of that reader is raised by
  core/rows, so an added row is found; it answers with the mask of its **template** row.
- **[D]** Masks of the stock rows: 0x1e00 for TUNE (202), PLAY (203) and LEV (209); 0 for CFADE (204), which is the template of `DK_ROW_ENCODER`.

So a parameter with the default template is never offered, and one with `DK_ROW_FADER`, `DK_ROW_TUNE` or `DK_ROW_PLAY` is.

## What a module does

`dk_machine_param_set_row(param, DK_ROW_FADER);` after `dk_machine_page_add_param`. The range stays 0 .. 127.

- **[D]** Measured on the emulator with `alexdorfler/nusynth`: the SRC group lists its own knobs (Oscillator, Pitch, ...), YES sets the destination.
- **[D]** The sound follows: LFO 1 on Pitch with a depth of 18.06 moved the note from 93 Hz to 589 Hz within 1.2 s; with a depth of 0 it stayed at one pitch.
- The LFO tick adds to the sound word in the block frame (finding 149), which is the word a machine's render reads, so the DSP code needs nothing.

## Open

- **[O]** The meaning of the four bits of 0x1e00.
- **[O]** Digitone II: not looked at.
- The better place for the repair is the encoder template itself (the mask of the added row), so that every module gains it.
