# digikit/mantra

Mantra gives a programmed track generative rests. For each track, a **generator** decides which
steps play in each pass. The other trigs rest. The pattern never changes: turn a track off, or
unload the module, and all its trigs play.

It is a run-time module (`.dkm`). It needs the `sequencer` and `shortcuts` services and `core/ui`.
Plan: [sequencer change](../../../../docs/plans/sequencer-change.md), sections 1.1 and 5.1.

## The generators

Each generator is a script of the [generator language](../../../../packages/script-lang/README.md). Three ship with mantra
(`scripts/`); the others are files on the card, which the Script tab of the Workbench page saves. All pass the same check, have the same kind of
declaration, stand in the same list and run the same way.

| Generator | What plays | Params |
| --- | --- | --- |
| `spiral` | `density` hits, spread like a Euclidean rhythm. The spread moves by the golden ratio each pass, so one hit moves and passes do not repeat. | `density`, `offset` (rotates) |
| `gravity` | The `density` heaviest places of the bar. A higher density only adds hits. | `density`, `map` (four on the floor, offbeat-led, broken) |
| `wander` | Exactly `hits` of your trigs that are not muted, or all when there are fewer. | `hits`; `change` (0: always the same, 100: new in each pass); `loop` (0: off, else repeat every 2 to 16 passes); `variation` |

`wander` is the example to copy for a script that reads the trigs.

## Saved scripts

The list has the shipped scripts first, then the saved ones by name.

| File in `data/digikit/mantra/` | What it is |
| --- | --- |
| `<name>.script` | the compiled script, the bytes of `compile` of `packages/script-lang` |
| `<name>.gen` | its text, for the page; mantra does not read it |

- The name is the generator's name and label: 1 to 20 letters, digits, spaces, `-` and `_`. Names
  that differ in letter case only are one name: a file with the name of a shipped script is
  left out, and of two files the first by name stays.
- At most 8 scripts, each at most 1024 bytes. With more, the first 8 by name are kept.
- Mantra reads the files at the start and on the `LoadScripts` query, in the UI task, one file in
  each tick. `GetState.scripts_revision` is a hash of the listed scripts when the last reading ended.
- `GetState.scripts_reading` says whether the last requested reading runs, is complete or failed.
  It runs from the reply of `LoadScripts` on. It failed when the listing failed, or when the store
  was busy and files were not read.
- A failed listing, or a read while the store is busy, ends the reading. The kept scripts stay; save
  the file again.
- A new file under the same name plays from the next pass.
- The page writes the text first and the compiled script second; it removes the compiled script
  first. So a save or delete that breaks off leaves at most a newer text than the script that plays,
  or a text with no script. Saving or deleting again completes it.
- A save over a name in another letter case keeps the saved spelling, because a track stores the name.
- A shipped or saved script starts in a background job: after a track is switched on its trigs all
  play until the first steps come (usually below 50 ms for one track; while a sample loads, until
  the load is done).
- With a missing or damaged file, the track plays all its trigs and keeps its values. A read that
  fails keeps the script that was there, and is logged; save the file again.
- A saved script takes about 150 bytes and its file size from the module arena.

## How to use it

Settings are stored for each voice track: on or off, the generator and its values. All voice tracks
can be on. Edit them on the device page or the Workbench page.

- `ctx.previous` is the list that the script returned for the pass that plays, cut to nothing past the
  length it had; it is not cut to the trigs. It is empty for the first pass (each PLAY), the first pass
  after a claim, and after another generator or a changed script. A changed setting makes the next pass
  again from the pass that plays. After a late pass, the next one starts from the steps that did play.
- A track whose stored generator is not in the list plays all its trigs and keeps its values.
- A track that another module has stays with that module. Mantra tries again at each tick.
- The track length comes from the firmware at each tick (`dk_sequencer_track_length`). When the
  firmware has no track length to read, it is 16 steps.

### The device page

Hold [TRK] and press [PAGE] (default keys of the action `mantra`). The page shows the selected
track. [TRK] and a trig key select another track.

- Title: track and generator, for example "T3 GRAVITY". "TAKEN" means that another module has the
  track. "T3 NO GENERATOR" means that the list lacks the generator.
- Knob A: ON. Turn right for on, left for off. It works also when the generator is missing.
- Knob B: the generator. Each generator keeps its own values.
- Knobs C and D: the first two params. [RIGHT] and [LEFT] move to params 3 and 4 (A and B there).
  The dots at the right edge show the page. With one page, the keys go to the firmware.
- A turned cell shows its value in place of its label, until the knob is still for 4 s.
- Knobs have the stock feel (finding 201). A wide range turns like a stock 0 to 127 param.
- The row of 16 steps is the page on the trig keys. A filled box plays: a trig that the generator
  picks. An outline rests: a trig that it does not pick. A dot has no trig, or a muted one. A bar
  marks the current step. A track that is off or taken shows every trig playing. With no known
  length or trigs (sequencer busy, pattern change) there is no row.
- While the transport is stopped, the row shows the first pass, which the next PLAY plays.
- [PAGE] goes to the firmware, which moves the trig keys to the next pattern page.
- [NO] closes the page. [YES] is not used.
- [PLAY], [STOP], [REC] and [TRK] + trig work with the page open. A plain trig key also reaches the
  firmware and can change a step (see design-system.md section 15).

A turn stores only the turned value, or ON and the generator. The module's tick then claims the
track and sends the steps. A write from older settings changes nothing.

### Freeze

Hold [FUNC] and turn knob A left, on a track that mantra controls. Mantra turns off for the track
and mutes the trigs that did not play. The other trigs do not change. So the rhythm you heard stays
as ordinary trigs, and you can unmute any of them by hand. The firmware has no undo for this.

- A stale or failed write changes nothing: mantra stays on and nothing is muted.
- A refused mute leaves the track off with no muted trig.
- On a track that is off, taken or without a generator, the turn only switches off.

### The Workbench page

The page (`workbench/`) lists all voice tracks: switch, generator, the steps, and "Off",
"Taken by another module" or "Generator missing". For the selected track it shows the settings and
the next 8 passes ("Now", +1, +2, ...). The page makes the passes after "Now" itself: it runs the
script that the device runs (`GetScript`) on the wasm interpreter, from the steps that play, the values,
the length, the trigs and the pass number. The interpreter loads when a track that is on is shown. Every control comes from the generator declaration that the
device returns. A pass longer than a bar wraps at each bar. A step is filled when it plays, an
outline when its trig rests, and dark with no trig or a muted one. A track with no trigs to play says so.

- The page asks for the state and the trigs about four times a second while it is open and visible.
  It reads the tracks again when the revision changes, and the generators too when
  `scripts_revision` changes. It makes the passes again only when one of their inputs changes.
- While the trigs of a track are unknown, the page shows none of its steps and says so. For an
  older mantra on the device it asks for an update.
- A track with no length shows no passes. A failed request is asked again.
- With an older mantra on the device, the page asks for an update. A script that fails shows the passes
  before it and why.
- A chosen generator shows no controls until the device returns its stored values.
- On a conflict or an error the device values come back, with a note.
- A write names the param of each value. The device ignores a name that the script lacks. An older
  page sends values by position: the device does not write them, and the reply shows the real ones.

Preview it with no device: `mise run wb:preview`, then Mantra in the sidebar.

### The Script tab

The page's second tab (`workbench/script-editor/`). You write, save, open and delete generators in the
[generator language](../../../../packages/script-lang/README.md) and see which steps play. Only
saving needs a device or the emulator.

- In the desktop Workbench, the editor, the compiler and the wasm load when the tab first opens.
  The one-file page bundle (the page in a `.dkmod`) holds them from the start.
- "Example" puts a short script or wander in the editor. It asks first when you changed the text.
- A script chooses which trigs play. It cannot add notes: the device drops a trig that the script
  leaves out.
- The preview has the track length, the params and a step sequencer. Click a step to add or remove
  a trig. Play runs pass after pass at the tempo (40 to 300 BPM). It makes no sound.
- A change of the script, a param, a trig or the length takes effect at the next pass while it
  plays.
- The preview runs on the page's thread, so a very large script or a high pass number can delay the
  page.

#### Saved scripts on the page

- Name the script and press Save. Save is off, with the reason beside it, with no device, until the
  saved scripts are listed, with no name or a bad name, with the name of a shipped script, with
  errors, with 8 saved scripts, and while a save or delete runs.
- After the files are written the page sends `LoadScripts` once and waits until the state no longer
  says that the card is being read. Then it looks once at the name (`GetGenerator`, `GetScript`):
  the device has these bytes; or it refused them; or the card was busy, so save again. A delete goes
  the same way. A device that does not answer for 10 s ends the wait.
- "Saved scripts" opens and deletes. A question comes before a changed text is replaced, before a
  save over another saved script, and before a delete.
- A script with no text on the card cannot be opened. An opened text that does not compile to the
  bytes of the `.script` file, or that has no such file, is "Not saved": save it to update the device.
- A mantra with no `scripts_reading` gets no files; the page asks for an update.
- "Not saved" marks a changed text. The Workbench does not ask before you leave the page: the text
  is then lost.

| File | What it does |
| --- | --- |
| `ScriptEditor.tsx`, `code-view.ts` | the component and the CodeMirror 6 editor |
| `examples.ts`, `ExampleChoice.tsx` | the example scripts (wander is the module's file) and their buttons |
| `script-library.ts` | the saved scripts of the target: list, open, save, delete |
| `saved-listing.ts` | the saved scripts that the file names of the card folder show |
| `script-name.ts` | the rule of a name |
| `script-draft.ts` | the document in the editor: its text, its name and what of it is saved |
| `ScriptFiles.tsx`, `AskFirst.tsx` | the name, Save and the list; the question before something is lost |
| `saved-declarations.ts` | the saved scripts of the preview with no device (`../preview.ts`) |
| `script-check.ts` | compiles the text 300 ms after typing stops |
| `completions.ts`, `hover-help.ts` | help from the built-in table and `namesAt` |
| `script-run.ts` | joins the interpreter, the passes and the playback |
| `preview-passes.ts`, `interpreter.ts` | make each pass from the one before on the wasm interpreter; both tabs |
| `playback.ts` | moves the position at the tempo |
| `preview-settings.ts` | keeps the trigs, the length, the tempo and the params |
| `shown-steps.ts` | the state of each step: plays, rests or empty |

## Timing

- Mantra sends the steps of pass N + 1 during pass N.
- It sends the steps of pass 0 at the claim and after each change of the inputs, also while the
  transport is stopped. The sequencer keeps them. Each PLAY and CONTINUE starts at pass 0.
- A track claimed during play has its steps from the next pass. Steps sent late are dropped, and
  the current steps go on.
- Steps are made again when an input changes: script, values, track length, or the trigs for a
  script that reads `ctx.trigs`.
- An edit plays in the next pass. An edit just after a pass starts can play one pass later.
- A script runs as a background job (`dk_job_post`):
  on the sample loader's task on the Digitakt II and Digitone II, and on the runtime's I/O task on
  the Syntakt. One script runs at a time. The tracks take turns in track number order.
- A result is dropped when the track was turned off, has another script, or its pass changed. A
  result from older inputs plays, and the pass is made again. So the steps follow a turning knob,
  one run behind.
- A result for a shorter length than the track now has rests no step past that length.
- A track that waits keeps its current steps.
- With no task to run jobs, scripts do not play (logged once). A failed script
  keeps the current steps and is logged once ("mantra script failed", codes in
  `packages/script-lang/decl/isa.toml`).
- The UI task loads the script at the start of each run, and the job runs the interpreter's copy.
  So mantra can read saved scripts while a job runs.
- A reading is one listing and at most 8 files, one in each tick. A listing waits while two other
  listings are open.
- Steps that the sequencer does not take (it is busy, or another module runs) are sent again at the
  next tick, with no new run. Steps of a pass that has started are dropped. Another refusal is logged
  once and the steps are not sent again.
- At each tick mantra asks for the length of each active track, and for the trigs of a track whose
  script reads them.
- After a pattern change, the first step of the first pass can follow the old pattern's trigs
  ([finding 250](../../../../docs/findings/250-wander-in-mantra.md)).

## Add a shipped script

Put `<name>.gen` in `scripts/`. Its first line is a comment: the description, at most 96 bytes (a longer one is cut at a
word). It declares its params, for example `param hits 0..length = 8;` or `param map choice("A", "B") = "A";`. A param's
label is its name with a capital. The script gets `ctx.length`, `ctx.pass`, `ctx.track`, `ctx.trigs` `ctx.random` and
`ctx.previous`. Stored settings keep the hashes of the names of a script and its params: a new name loses them.

After each change to a script, run this command and commit the result:

```sh
node packages/script-lang/scripts/generate.ts
```

It writes `src/c/generator/shipped_scripts.c` and `shipped_scripts_count.inc`, so the module build
runs no JavaScript. `@digi/script-lang:check-generated` fails when a file is stale.

## Files

The folders of `src/c/`. The includes between them go one way:

- `mantra_module.c` includes `mantra` and `page/`.
- `page/` includes `mantra` and `settings/`.
- `workbench/` includes `mantra`, `settings/` and `generator/`.
- `mantra` includes `passes/`, `track/`, `settings/` and `generator/`.
- `track/` includes `passes/pass_inputs.h` and `generator/`.
- `passes/` and `settings/` include `generator/`.

| File | What it does |
| --- | --- |
| `mantra.c` | keeps each track in line with its settings, and picks the next pass to make |
| `mantra_module.c` | module start, tick and the page action |
| `track/mantra_track.c` | the state of one track: claim, prepared passes, current steps |
| `track/track_reader.c` | reads a track from the sequencer |
| `passes/pass_request.h`, `pass_inputs.c` | a request for one pass, and the values that decide it |
| `passes/script_runner.c` | runs the script of one pass in a background job |
| `generator/script_vm.h`, `script_vm/` | the script interpreter (Rust, `packages/script-vm`) |
| `generator/mantra_script.c` | one checked script: its name, bytes and params |
| `generator/script_store.c` | the list of scripts: shipped, then saved |
| `generator/shipped_scripts.c` | the bytes of the shipped scripts (generated) |
| `generator/script_reader.c` | reads the script files of the card |
| `generator/step_mask.c` | the bit field of the steps that play |
| `generator/name_hash.c` | the FNV-1a hash of names and revisions |
| `settings/track_settings.c` | reads and writes the settings keys `t0` to `t15` |
| `settings/track_value.c` | the stored bytes of one track; format in `track_value.h` |
| `page/mantra_page.c` | the device page: view, drawing, input, Freeze |
| `page/mantra_cells.c` | the knob cells: ranges, text, edits |
| `page/mantra_steps.c`, `page_title.c`, `track_input.h` | the step row, the title, the page's track |
| `workbench/mantra_queries.c` | answers the queries of `workbench/mantra.proto` |

`workbench/` (in the module folder) is the Workbench page.

The queries are `GetGenerator`, `GetParam`, `GetTracks`, `SetTrack`, `GetState`, `GetScript`,
`GetTrigs` and `LoadScripts` (`Preview` is not used; it keeps its place, as a call carries the number
of its method); [`workbench/mantra.proto`](workbench/mantra.proto) describes each one. The largest
replies are 173, 512, 706, 94, 658, 785, 416 and 0 bytes. `SetTrack` is safe to repeat.

## Tests

```sh
pnpm nx:pilot run digikit/mantra:test-host              # C host tests
pnpm nx:pilot run digikit/mantra:test-host-integration  # device page, scripts on wasm, saved scripts
```

- The folders in `tests/` follow `src/c/`, with one driver for each owner; fakes are in
  `tests/fakes/`. `tests/build-harness.ts` finds the module's C files by folder, so a new `.c` file
  needs an entry only in `module.toml`.
- Host: each owner of `src/c/`, and the module over fake services, jobs and scripts
  (`mantra-sync-driver.c`, `mantra-scripts-driver.c`; `fakes/fake-scripts.h`).
- Integration: the device page (`page/mantra_page_*-driver.c`), and the shipped scripts on the wasm
  interpreter (`generator/shipped-scripts.integration.test.ts`; `generator/c-steps.txt` has the steps of the former C
  versions of spiral and gravity).
- Workbench page: `mantra-store.page.test.ts` and `mantra.page.test.ts`.
- A script with `ctx.previous` gives the same passes on the device and on the page
  (`script-previous.integration.test.ts`).
- Script tab: `script-completions.test.ts`, `script-diagnostics.test.ts`,
  `script-preview-passes.test.ts`, `script-playback.test.ts` and `script-run.test.ts` (unit), `script-editor.page.test.ts`
  (the editor with a fake interpreter), `script-preview.integration.test.ts` (the examples on the
  real wasm).
- Saved scripts: `generator/saved-scripts.integration.test.ts` (the reader and a playing track, with
  the Rust of `script_vm/` over a fake card), and `saved-scripts.device.test.ts`.
- Device: `wander.device.test.ts` (the script and Freeze), `freeze.device.test.ts`, and
  `rested-steps-silent.device.test.ts` (audio: rested steps are silent).

## Limits

- A declaration: 18 bytes of a param name, 24 of a choice, 96 of description, 4 params, 2 to 16 choices.
  A write of 4 values with their names must fit the request of a query (149 bytes).
  Source: `packages/script-lang/decl/isa.toml`. The compiler refuses more; only the description is cut.
- A stored track value is at most 128 bytes. All 16 tracks use at most 2384 bytes of the 8 KiB
  settings record.
- An exported `.dkmod` of mantra does not build, because `packages/script-vm` is outside the folder.
