# Hardware checks

Some checks need a real device, because the emulator cannot show them. Each section lists the steps for one change, what to look for, and what to send back if something fails. Run them in one hardware session at the end of a milestone. Read the hardware warning in [DEVELOPMENT.md](DEVELOPMENT.md) first.

## Mantra, generative rests (Digitakt II, Digitone II, Syntakt)

The device tests prove the rested steps on the Digitakt II and Digitone II emulations, and wander's choice from the trigs on all three. Not proven there: the workbench page against a device, and any sound on the Syntakt. Load `digikit/mantra` with the services it needs and open Mantra in the workbench's sidebar. Program track 1 with a trig on all 16 steps and play.

1. **Gravity.** Turn track 1 on, choose Gravity, density 4. From the first pass on (also after STOP and PLAY, and after a MIDI stop and continue) only steps 1, 5, 9 and 13 sound, and "Now" on the page shows the same.
2. **An edit while it plays.** Drag density to 8, then 16: steps are added from the next pass on. The slider ends at the track's length.
3. **Spiral,** density 4: four hits a pass, and one of them moves from pass to pass. The rows +1, +2 and so on come true as the passes go by.
4. **Switch to Gravity and back:** each generator still has its own values.
5. **Track length.** Give the track another length, 12 for example, then on the Digitakt II or Digitone II play only some of its pages. Every step that plays is shaped, and the pattern repeats at the length.
6. **Turn the track off,** then unload the module: each time all its trigs sound again.
7. **Saved.** Set two tracks, save the project, load another and come back: the page shows the right settings each time. Restart the device: they are still there.
8. **On the device,** hold [TRK] and press [PAGE]: mantra's knob page of the selected track opens. Compare it with a stock parameter page (for example [SRC]): the four knob cells sit where the stock page's first row has them, and the row of 16 steps below is in four groups of four, each under its knob. The title says "T3 GRAVITY" (the track and the generator), with TAKEN after it when another module owns the track, or "T3 NO GENERATOR" when this build lacks the stored generator. Knob A is ON (a switch: turn right to switch on, left to switch off, more turning does nothing), B the generator, C and D its first two parameters (the encoders turn them, one step a detent, a larger one when pushed in); the third and fourth parameter are on a second page that [LEFT] and [RIGHT] show (in cells A and B, with the page dots at the right edge). The row of steps is the page the trig keys show: filled box = the step plays, outline = its trig rests, a small dot = no trig (or a muted one), a bar under a box = the playhead; steps past the track's length are not drawn. Set RECORD on (grid recording) with a track longer than 16 steps and press [PAGE]: the trig keys and the row move to the next page together (the page wraps to the first), and [PAGE] outside grid recording does nothing, as on the stock screens. While the transport is stopped the row shows the first pass and no bar; [PLAY] shows the bar run along the row and the row change with each pass; [STOP] twice shows the first pass again. Turn a knob: that cell shows its value inverted, and the Workbench page shows the same value. [YES] is not used (knob A switches the track on and off; a track that is off can be edited), [NO] closes the page, [TRK] + a trig key selects another track and the page follows. [PLAY], [STOP] and [REC] work with the page open. Not yet true: a plain trig key reaches the stock screen under the page and can change a step (the key rule of docs/design/design-system.md section 15 will stop it at the page).
9. **The trig keys.** In grid recording (RECORD) with Gravity on: the trigs of steps that gravity rests show another colour (the emulator reads 0x1a on the Digitakt II and Digitone II, 4 on the Syntakt; the colour on the device is not yet seen). Stopped, they show the first pass; change the density and the keys follow at once; PLAY: they show the pass playing; STOP shows the first pass again. A trig with a parameter lock on the selected parameter stays the plain colour (known). Send a photo of the keys stopped and playing.
10. **Freeze.** With Gravity at density 4 on track 1 (a trig on all 16 steps), open the page, hold [FUNC] and turn knob A (ON) left. The rested trigs (all but 1, 5, 9 and 13) are muted: the grid shows the stock look of a muted trig on them, and mantra is off for the track (the page shows OFF). Play: the same four steps sound as before, and the muted trigs are silent. Unmute one by hand (select the trig and the stock mute control): that step sounds again, with its notes and locks as they were. Turn ON right again: mantra shapes the track on top of what is left. Repeat with the transport stopped: the Freeze goes by the first pass. Without [FUNC], ON left only switches off and every trig sounds again. On the Syntakt the same (64 steps).

11. **Wander.** Put a trig on 11 steps of track 1. Open the page ([TRK] + [PAGE]). Turn knob A on and knob B to WANDER. Knob C is Hits (default 8), knob D is Change. [RIGHT] shows Loop and Variation.
    - Hits 4: exactly four of your trigs sound in each pass, and the four change slowly from pass to pass.
    - Change 0: the same four in each pass. Change 100: a new four in each pass.
    - Loop 4 with Change 100: the sequence repeats every 4 passes. Variation 1: a different sequence.
    - Hits above the number of trigs: all trigs sound.
    - Turn RECORD on, then remove or add a trig. Stopped: the trig keys change at once. Playing: the next pass, or the one after, uses the new trigs.
12. **Wander, a pattern change.** Use two patterns with different trigs on track 1, with wander on. Change the pattern while playing and listen to the first pass of the new pattern. Expected (emulator, [finding 250](findings/250-wander-in-mantra.md)): the old pattern's trigs decide the first step, so it can sound or stay silent wrongly. All later steps and passes use the new trigs.
13. **Wander, timing** (Digitakt II first; the emulator cannot show this). Turn wander on for all 16 tracks, with a trig on all steps and a pattern of 128 steps. Set Hits 8 and Change 100, and play at 120 BPM, then at 300 BPM. This is the worst case: about 180,000 ColdFire instructions for each pass of each track, one track at a time in the background.
    - The screen and the knobs stay responsive, and audio does not drop out.
    - Each track still changes its choice in each pass. A track with the same choice for two passes is late.
    - Repeat with 16 steps at 300 BPM.
    - With wander on a few tracks while playing, load a large sample or a project with many samples. The tracks can keep their choice during the load, and must change again after it. The script runs on the sample loader's task, and the emulator did not measure this.
    - Send what you see and the workbench log. The line "mantra script failed" must not appear.
14. **A saved script.** On the Script tab of the Workbench page, connected to the device, write a script, name it "My steps" and press Save. The page says "Saved". On the Tracks tab and on the device, the generator list shows it after the built-in ones. Choose it and play.
    - Change the script and press Save while it plays: the new steps play from the next pass, with no gap and no restart. Listen for a click or a late note.
    - Save while a large sample pool loads (load a project that uses many samples). No fault and no wrong notes. The page says "Saved" after the load, or that the card was busy; then Save again.
    - Delete the script while it plays (Delete, then confirm): all trigs play, and the track keeps its values.
    - Save it again, then restart the device: the script is in the list and the track plays it.
15. **Many tracks, fast tempo** (Digitakt II first). A trig on all 16 steps, 300 BPM. Turn on Spiral for all 16 tracks, then Gravity for all, then Wander for all.
    - Each pass of each track changes as the page shows it. No track keeps a choice for two passes where it should change.
    - The screen and the knobs stay responsive, and audio does not drop out.
    - Load a large sample while they play. Tracks can keep their steps during the load, and must go on after it.
    - Save another version of a saved script while it plays: no click and no late note.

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
- Once only: in SETTINGS > DIGIKIT > MODULES, press YES on each of the three that reads UNLOADS AT RESTART or has no status, then NO, and answer YES to APPLY n CHANGES?. Check that they come back after a power cycle.

### 3. Solo a track

1. Make a pattern with trigs on several voice tracks, for example tracks 1 to 4, and press PLAY.
2. Hold **NO** and press **TRIG 2**. Only track 2 plays; the other voice tracks fall silent from the next step.
3. Still holding NO, press TRIG 3. Track 3 joins the solo. Press TRIG 2 again, and track 2 leaves it.
4. Toggle the soloed tracks off. Every track plays again.
5. Syntakt only: with the FX track active, solo a voice track. The FX track keeps playing. On Syntakt the voice tracks are TRIG 1 to 12; on the Digitakt II and Digitone II, TRIG 1 to 16.
6. Track-manager: hold **TRK** and press **YES**. A track-name hint appears.

### 4. Health and memory

- SETTINGS > DIGIKIT > HEALTH: no MEM, BAD or DMG flags.
- SETTINGS > DIGIKIT > MEMORY: the three modules use about 31 KiB of the 2 MiB arena (measured on the emulator).

### 5. Soak

Play a pattern for about ten minutes with a solo on, toggling it now and then, and change pattern a few times. There must be no crash, stuck note or hang.

### Not covered here

- The interrupt stack margin under the sequencer's relay has no hardware readout. It is measured on the emulator (`DIGI_STACK_WATCH`, [INSTRUMENTATION.md](INSTRUMENTATION.md)).
- The Syntakt patch path is experimental. Note anything that differs from the Digitakt II and Digitone II.

### If something fails

Send:

- the device log: `mise run dk:log -- --port Digitakt follow` (saved under `out/runs/device-logs/`);
- a screenshot: `mise run dk:screen -- out/runs/shots/screen.png --port Digitakt`;
- a crash record, if there is one: `mise run dk:log -- --port Digitakt crash --image out/patch/digikit-dt2.syx`.

For the Digitone II or Syntakt, use that device's port name in `--port`.
