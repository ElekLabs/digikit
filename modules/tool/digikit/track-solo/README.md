# digikit/track-solo

Solo a track. A run-time module (`.dkm`); it needs the `shortcuts` and `sequencer` services (its imports say so).

- Hold [NO] and press a track key ([TRIG 1] to [TRIG 16]): that track is soloed and the other tracks play no trigs. Press the same key again to unsolo it. Several tracks can be soloed
  together. With no track soloed every track plays. The press is swallowed, so the stock track selection does not see it.
- Unloading the module gives every track back: the sequencer service lifts the module's claim.
- The soloed tracks are the module's own state (`src/c/solo.c`). They do not survive a reload of the shortcuts or the sequencer service: the core takes the module down first, and `init` starts with no
  track soloed.

Policy only. The module declares the action `solo` in `module.toml` (default keys: hold NO, press the group `track`; patchkit warns at pack time when a default takes a stock key combination).
The binding belongs to the shortcuts service, which may give the action other keys later. The mask of skipped tracks goes to the sequencer service ([sequencer plan](../../../../docs/plans/sequencer.md)).

Tests: `pnpm nx:pilot run digikit/track-solo:test-host` builds the C driver of `solo` with `cc` and runs it. The device test (`tests/track-solo.device.test.ts`) solos a track with the keys and reads the
level of each track from the audio.
