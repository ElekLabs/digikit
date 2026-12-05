# hw:test: the hardware test suite of the device-test image

Checks a Digitakt II running OS 1.17 with the device-test image (`out/patch/devtest-flash.syx`) and the files of `out/devtest/HOWTO.md`
(system package, port file, services, digikit/debug, digikit/remote, XFADE). The same tests run on the emulator, which boots the same image
bytes (the suite checks the hash), so the suite is validated without the device.

```sh
mise run hw:test -- --port Digitakt --scratch-ok            # every test on the device
mise run hw:test -- --port Digitakt --scratch-ok xfade jump # some tests
mise run hw:test -- --port Digitakt --scratch-ok --failed   # the tests that failed in the last run
mise run hw:test -- --port Digitakt --scratch-ok soak --soak 10
mise run hw:test -- --emu                                   # the emulator, headless (about 30 min)
```

stdout is one line per test (`PASS id 12.3s`, `FAIL id: reason`, `SKIP id: reason`) and a summary line. The run folder
`out/runs/hw/<time>/` holds `results.json` (status, seconds, reason and metrics per test, what was sent, the teardown, the knobs the teardown put back), one folder per test
(WAVs of every capture, PNGs, `metrics.json`, `fail-diagnosis.json` with HEALTH, guard counters, settings and INFO at a failure, `error.txt`
with the trace of an unexpected error) and `log.jsonl` (the device log of the run). `out/runs/hw/last.json` is the last run, for `--failed`.

## Before the first run on the device

1. Flash and set up the device as in `out/devtest/HOWTO.md` (digikit/debug and digikit/remote must be loaded).
2. Make the test sample (both tracks use it; pitches are measured against each track's own note 60): `uv run python -c "from pathlib import Path; from tools.device.hwtest import audio; audio.tone_wav(Path('hwtest.wav'))"`
   (0.25 s of 440 Hz, then 220 Hz, 3 s) and copy it to the +Drive with Elektron Transfer.
3. Make a scratch project (a new project, nothing in it you need): pattern A01, track 1 machine XFADE with the test sample on its SAMP
   (knob D is the stock SAMP: turn D, FUNC + YES, pick the file, as on ONESHOT), track 2 the stock sample machine with the test sample. Save the project, load it again.
   Check LEV (knob H) of track 1: a scratch project made before knob D became the stock SAMP holds XFADE's old SAMP word there (LEV 0, silent).
4. Run with `--scratch-ok`. Do not touch the device while the suite runs.

Before the first audio test the suite plays one note on track 1 and checks that it reaches the capture (audio preflight). If the capture is
silent or unavailable it says why in the summary line (for exact digital silence on macOS: the app has no Microphone permission) and runs
only `boot`.

## What each test checks

| id | checks | emulator |
| --- | --- | --- |
| boot | INFO runtime version and image id against `devtest-flash.syx`, no safe mode or crash; digikit/remote, debug and XFADE loaded without guard faults; a HEALTH event with CPU and DSP load below 80 % | all |
| xfade | PLAY / STOP cycles in FWD.L, FWD.L + XFD, REV.L + XFD, STRETCH and with every device-test setting on: every PLAY sounds and starts from the first frame (the STOP/PLAY silence seen on the device; a failure writes the device's state next to the WAV); XFD loop and STRT/LEN turns without a click; SPEED p-lock; the page-2 playhead column; knob D (stock SAMP): the same keys on XFADE and the stock machine draw the same list, select the same slot, and both play it | all |
| plock | trig + FUNC + TUNE: one octave per detent (read from the note's pitch) up to 5 octaves, more turns stay there and the note plays (no ERR), one down; the same at VOICES 4; TUNE SNAP SEMI: one semitone per detent; TRK + FUNC + TUNE an octave, TRK + TUNE a fine step; FUNC + TUNE without a trig moves the Sound word by an octave | all |
| jump | DIRECT JUMP OFF: stock change at the pattern end; ON: within two steps, same position; up to ten fast picks at the project tempo and at a tap tempo near 210 BPM: last pick wins, no dropped step; a jump to a pattern with another kit and back: XFADE still sounds. B is A01 copied without trigs (A02 is overwritten); the checks use steps 1 to 16 (a longer pattern is silent after 16) | all |
| voices | VOICES 1 = stock (mono), VOICES 4 (reserved) chord, a reserved voice kept under 16 notes of a DYN track, Nina stealing among DYN tracks and no click, no stuck notes, PARA 32 notes on the stock machine and on XFADE (VOICES 16, the others DYN), a paired note's velocity, ANALOG 0 = stock and 127 detunes; the DIGIKIT pages, the TUNE SNAP pop-up and the VOICES list open whole | all |
| notes | note lists on track 2 at VOICES 4: a chord live-recorded on the first step, a softer, shorter bass overdubbed on it on the next pass; playback has all four notes, the bass at its own lower level (the sounding times are recorded, not checked) | all |
| soak | `--soak` minutes of dense playback with chords: HEALTH dsp_max, faults, dropouts, USB audio overflows | all but overflows (device only) |

On the device the audio is the Digitakt's USB audio input (PortAudio through `sounddevice`, as `tools/device/devprobe.py`); on the emulator
it is the PCM tap. The analysis is the same code. Only the USB audio transport itself (overflows, the device clock) is device-only.

## Known emulator limit

A `DSP_STOPPED` on the emulator, followed by a reset into safe mode (`E_PROTO` and "no reply" afterwards), can be an emulator defect
rather than a device fault. The emulator keeps ASTATX partly unknown (multiplier flags), and its DM store drops a value that is not fully
known (`_dm_write`). So when the RTOS interrupt saves ASTATX and restores it, the restore reads a stale word. If the core-timer interrupt
(IRPTL bit 22, vector `0x90058`) lands inside the stock enter-critical routine at `0x1c0ee8`, between the `BTST MODE1` and its conditional
`R2 = R2 + 1`, the routine records "interrupts were off", so IRPTEN stays clear. The audio task then spins without notification, and the
heartbeat freezes (DT2 1.17, `boot xfade` on image `d1d21cb4`: block 147288). That is the signature; any other stop is a real failure. Which
block is hit depends on timing (test order, package size). Run the cases singly to step around it. A DSP flag model fix is pending.

## Safety (enforced in code)

- **One allowlist** (`guard.py`): every byte goes through `Policy.check` in `target.py`. It passes the digikit read commands (INFO, LIST,
  MODULES, CAPACITY, SETTINGS read, LOG, LOGCFG), digikit/remote input, the MidiRpc Screenshot, MIDI notes and all-notes-off. It refuses store
  writes and deletes, RENAME, MKDIR, CLEAR, RELOAD/LOAD/UNLOAD, any other MidiRpc request, any other SysEx (an OS image), program changes and
  transport messages. SELECT passes only with the selection read at the start, and RESTART only right after it (the suite never changes the
  selection). `tests/digikit/test_hwtest_guard.py` checks the refusals, that only `target.py` sends, and that the package starts no
  program and never imports patchkit (no flash, no syspkg).
- **The project**: the device needs `--scratch-ok`; without it the suite prints one line and stops. Tests change pattern A01 and A02 of the
  loaded project (trigs, the XFADE knobs, the tempo of A01, which `jump` puts back) and never save the project; FUNC + NO reloads the pattern
  at the start of each test.
- **Knobs and parameters**: every Sound word a turn moves is kept from the debug log's PARAM_CHANGE events (pattern, track, word, the value
  before the run's first change and the value now; `Panel.touched`). The teardown reloads every pattern the run selected with FUNC + NO
  (knobs, trigs, machine and tempo from the temp area: what the project loaded with), also after a failure, a time-out or Ctrl-C. Then
  the self-check compares the project with the start of the run: per pattern A01, A02 and track 1, 2 the screens of page 1 of SRC and both
  pages of FLTR, AMP and FX (below the title bar), on the emulator also every Sound word of the 16 tracks. A knob left changed or a page that looks
  different is named in the summary line (`TEARDOWN: ...`) and the run exits 1. The project must be saved and loaded before the run
  (step 3): edits that were not saved are not in the temp area and are lost with the reload.
- **DIGIKIT settings**: DIRECT JUMP, VOICES, PARA and ANALOG are read from the settings record at the start, changed through the menu (the
  screen is checked against a mark before every YES) and put back at the end; the summary line names any that could not be.
- **Exit**: on success, failure, a time-out or Ctrl-C the teardown lets go of every key, stops the transport, sends note off and all notes off
  on 16 channels, puts the settings and the log level back.
- **Limits**: remote inputs at least 40 ms apart, every reply and every test under a time-out, and the run stops at the first fault event,
  guard counter increase, safe mode, crash record or HEALTH reading above 95 %.

## Adding or tuning a test

A test is `cases/<id>.py`: a docstring that says what it checks, `ID`, `TIMEOUT_S`, the thresholds as constants at the top and `run(ctx)`.
Add the id to `ORDER` in `cases/__init__.py`. `ctx.s` (`scene.py`) has the scratch-project steps (`reset_pattern`, `track`, `trigs`,
`src_page`, `play`, `note_capture`, `capture`), `ctx.p` (`panel.py`) the keys, encoders (`knob` sets a Sound word by read-back), MIDI notes and
screen marks, `ctx.dk` (`digikit.py`) the DIGIKIT settings, `audio.py` the measurements; `ctx.check(cond, why)` fails the test with WHY,
`ctx.metrics` goes to the run folder. A new screen that the suite must recognise before a key gets a mark in `learn.py`: run
`mise run hw:test -- --emu --learn-marks` and commit `marks.json`. While iterating on the emulator, `--keep-emu` reuses one prepared emulator
between runs (stop it with `kill` and the pid in `out/runs/hw/emu-keep/emu-run/current.json`).
