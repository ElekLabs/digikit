# Hardware checks

Some checks need a real device, because the emulator cannot show them. Each section lists the steps for one change, what to look for, and what to send back if something fails. Run them in one hardware session at the end of a milestone. Read the hardware warning in [DEVELOPMENT.md](DEVELOPMENT.md) first.

## Mantra, generative rests (Digitakt II, Digitone II, Syntakt)

The device tests prove the rested steps on the Digitakt II and Digitone II emulations. Not proven there: the workbench page against a device, and any sound on the Syntakt. Load `digikit/mantra` with the services it needs and open Mantra in the workbench's sidebar. Program track 1 with a trig on all 16 steps and play.

1. **Gravity.** Turn track 1 on, choose Gravity, density 4. From the first pass on (also after STOP and PLAY, and after a MIDI stop and continue) only steps 1, 5, 9 and 13 sound, and "Now" on the page shows the same.
2. **An edit while it plays.** Drag density to 8, then 16: steps are added from the next pass on. The slider ends at the track's length.
3. **Spiral,** density 4: four hits a pass, and one of them moves from pass to pass. The rows +1, +2 and so on come true as the passes go by.
4. **Switch to Gravity and back:** each generator still has its own values.
5. **Track length.** Give the track another length, 12 for example, then on the Digitakt II or Digitone II play only some of its pages. Every step that plays is shaped, and the pattern repeats at the length.
6. **Turn the track off,** then unload the module: each time all its trigs sound again.
7. **Saved.** Set two tracks, save the project, load another and come back: the page shows the right settings each time. Restart the device: they are still there.
8. **On the device,** hold [TRK] and press [PAGE]: mantra's page lists the tracks it shapes, and [NO] closes it. Do not turn the encoders while it is open: until the view step of docs/plans/shortcuts.md is in, a turn can reach the screen underneath.
9. **The trig keys.** In grid recording (RECORD) with Gravity on: the trigs of steps that gravity rests show another colour (the emulator reads 0x1a on the Digitakt II and Digitone II, 4 on the Syntakt; the colour on the device is not yet seen). Stopped, they show the first pass; change the density and the keys follow at once; PLAY: they show the pass playing; STOP shows the first pass again. A trig with a parameter lock on the selected parameter stays the plain colour (known). Send a photo of the keys stopped and playing.

If something is wrong, send the device, the step, a screenshot of the page and the workbench's log.

## Sequencer, shortcuts and track-solo (#1069)

Devices: Digitakt II OS 1.17, Digitone II OS 1.12 and Syntakt OS 1.42. Run the same steps on each device; the device differences are noted.

### 1. Flash the patched firmware

- From the site: on the [Firmware page](https://eleklabs.github.io/digikit/firmware/), choose the stock `.syx` and flash it over USB.
- From the command line (Digitakt II shown; for the others use `firmware/Digitone_II_OS1.12.syx` or `firmware/Syntakt_OS1.42.syx`):

  ```sh
  mise run patch -- --firmware firmware/Digitakt_II_OS1.17.syx -o out/patch/digikit-dt2.syx
  mise run patch:preflight -- out/patch/digikit-dt2.syx
  ```

  The preflight must print `PREFLIGHT OK`. Drop the `.syx` on Elektron Transfer and press YES on the device.
- If the device does not start with modules, hold RECORD at power-on to start without them.

### 2. Load the modules

- On the Transfer page, install **track-solo** and press **Load**. This is a live load, with no restart. It puts the **sequencer** and **shortcuts** services it needs on the card first.
- Once only: tick the three in SETTINGS > DIGIKIT > MODULES and choose APPLY & RESTART. Check that they come back after a power cycle.

### 3. Solo a track

1. Make a pattern with trigs on several voice tracks, for example tracks 1 to 4, and press PLAY.
2. Hold **NO** and press **TRIG 2**. Only track 2 plays; the other voice tracks fall silent from the next step.
3. Still holding NO, press TRIG 3. Track 3 joins the solo. Press TRIG 2 again, and track 2 leaves it.
4. Toggle the soloed tracks off. Every track plays again.
5. Syntakt only: with the FX track active, solo a voice track. The FX track keeps playing. On Syntakt the voice tracks are TRIG 1 to 12; on the Digitakt II and Digitone II, TRIG 1 to 16.
6. Track-manager: hold **TRK** and press **YES**. A track-name hint appears.

### 4. Health and memory

- SETTINGS > DIGIKIT > HEALTH: no MEM, BAD or DMG flags.
- SETTINGS > DIGIKIT > MEMORY: the three modules use about 31 KiB of the 512 KiB arena (measured on the emulator).

### 5. Soak

Play a pattern for about ten minutes with a solo on, toggling it now and then, and change pattern a few times. There must be no crash, stuck note or hang.

### Not covered here

- The interrupt stack margin under the sequencer's relay has no hardware readout. It is measured on the emulator (`DIGI_STACK_WATCH`, [INSTRUMENTATION.md](INSTRUMENTATION.md)).
- The Syntakt patch path is experimental. Note anything that differs from the Digitakt II and Digitone II.

### If something fails

Send:

- the device log: `mise run dk:log -- --port Digitakt follow` (saved under `out/runs/device-logs/`);
- a screenshot: `mise run dk:screen -- out/runs/shots/screen.png --port Digitakt`;
- a crash record, if there is one: `uv run python -m tools.device.dklog crash --image out/patch/digikit-dt2.syx`.

For the Digitone II or Syntakt, use that device's port name in `--port`.
