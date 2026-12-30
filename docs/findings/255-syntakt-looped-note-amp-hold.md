# A looped SHOT note on the Syntakt sounds on while AMP HOLD is at its maximum

Syntakt OS 1.42, emulator, 2026-12-31. Marks: **[D]** measured once, **[O]** open.

**[D]** A SHOT note with a loop, started from a TRIG key, keeps sounding after the key is released and after STOP twice, when the track's sound has AMP HOLD at its maximum (the AMP page draws a flat envelope). That is the sound INIT TRACK SOUND leaves.

Level of the output, one peak per moment (release at 1.5 s, STOP twice at 3.5 s):

| Case | held | 1.8 s | 3.2 s | 4.2 s | 4.7 s |
| --- | --- | --- | --- | --- | --- |
| main (d95274b036), PLAY FWD.L or REV.L | 0.0199 | 0.0199 | 0.0199 | 0.0199 | 0.0199 |
| loop-start branch, FWD.L with LOOP 0 and XFD 0 | 0.0199 | 0.0199 | 0.0199 | 0.0199 | 0.0199 |
| loop-start branch, the same, AMP HOLD turned down | 0.0199 | 0.0199 | 0.0053 | 0.0020 | 0.0012 |
| stock drum machine on track 1 | 0.0092 | 0.0015 | 0.0001 | 0 | 0 |

**[D]** So the stock amp ends the note, not the voice: the peer voice never ends a loop by itself (as the SHARC voice; `modules/machine/digikit/shot/README.md`), and the stock drum machine ends by its own decay. With a finite HOLD the looped note fades out. Main does the same, so this is not from the loop start and the fade.

**[O]** Whether STOP twice on the hardware ends a stock sound that the amp holds, and ends this one.
