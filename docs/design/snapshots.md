# Snapshots

A snapshot keeps the knobs the user chose; a project has 16. **[D]** measured once, **[I]** inferred, **[O]** open.

EDIT, turn knobs, YES: the changed knobs are kept and go back. YES + TRIG 1 to 16 sets a snapshot, the same again puts it off. MORPH moves between two and is not
built yet. The page is the grid of 16. Screens: the stories `sdk/stories/scenarios/snapshots.c`.

## The frame: one interface below, none above

```text
   shortcuts, MIDI mappings, Workbench, scripts
                     |  one numbered action of the module (snapshot 1 to 16); MORPH later: a parameter
          digikit/snapshots  (module: snapshots, EDIT, way back)
                     |  dk_param_id + track: next, info, get, set
             parameter directory (system package)
          /                  |                     \
   modules' knobs     services/device-knobs     a kind that joins later
  (machines, fx)      (the device's knobs)
```

Snapshots know only `dk_param_id`, a track and the directory. The device's knobs, our machines, effects and filters are alike to them.

## The device's knobs: `services/device-knobs`

It owns one concept, the knobs of a sound track that the device itself has. Its `DeviceKnobStore` part joins the directory, which forwards a request by the module part
of the id: the reserved value "device" goes to the store, every other id as before. The directory does the reading and writing; the store only says which knobs
there are, what a knob is called, its range, and the firmware's row for it on a track. No store loaded: `DK_E_NOT_FOUND`.

- A knob is `(owner, place)` of the stock parameter rows, 16 bits, the same over the OS versions of a device (finding 249). Of two rows of one knob the wider
  range is used. Its item number also holds a 12-bit tag of its row (the check that the midi service saves, folded): a later OS that numbers the rows differently
  answers "no such knob" for a saved id, never another knob. The top 4 bits are the kind of the knob, which gives its scope (0: a sound track); an effect's knob
  or a parameter without a track takes another kind.
- A track has the knobs of its machine type, of its filter type (owner: the first filter owner plus the type, DT2 and DN2 [D]) and the ones every sound has. The
  Syntakt's analog tracks and the FX track are never named.
- `dk_param_next` from `{0, 0}` gives only the modules' parameters, so a module's list does not grow when the service is loaded. `dk_device_knobs_first(track)` gives the
  first device knob and `dk_param_next` goes on from it. `dk_device_knobs_live_kit()` gives a number of the active kit, whose Sound objects
  the parameter calls read: where it lies in the project's data, the same after a restart. The kit, and the Sound of a track, come from the firmware's accessors
  (ports), not from an address in the device file.
- A module gets the service by calling one of these two. A saved id alone does not load it.
- MORPH later needs a parameter that belongs to no track: the directory knows none, a CC maps only to a knob with a firmware row, and the Workbench sets no
  parameter. The ids and the store have room for it.

## The module: `modules/tool/digikit/snapshots`

Owners: `snapshot` (one: its knobs), `knob_list`, `snapshot_store` (project settings), `way_back`, `recall` (pure: what a key press writes, and the new way back),
`edit`, then pages and drawing without decisions. The runtime calls sit behind one table that a host test replaces. The action "snapshot" calls the same
path as the keys.

- **A turned knob wins.** Off restores only knobs that still hold the value we wrote. Another snapshot puts the first off and itself on in one pass; a shared knob
  is written once.
- **One way back for each kit** (agreed 31 December). The 16 snapshots belong to the project and can be used in every pattern. Which one is on, and the way back,
  belong to the pattern's kit, and the page shows what is on in the pattern one is in. So a press in another pattern leaves this one as it is. Example: cutoff 40
  in pattern A, set snapshot 1; cutoff 70 in B, set snapshot 2; snapshot 1 again in A gives 40, snapshot 2 again in B gives 70, also after a save and a load.
- **An entry leaves the way back only when its value was put back or the hand has moved the knob.** A knob that is not there (another machine, a module not loaded)
  is skipped, counted and kept; with no snapshot on, it is put back as soon as it can be read. A busy service refuses the whole press.
- The way back is saved before a knob is written. A project that takes no write refuses the press (PROJECT FULL) and no knob moves.
- Knobs are written by the stock setter, flags `(0, 0, 1)`: no step lock, no MIDI out [D, finding 238].
- EDIT compares one track in each pass of its 50 ms timer, and the selected track in every pass; YES and NO compare all tracks once more. It holds the kit's
  own values of all knobs (`own_values`, `dk_alloc`) from EDIT until YES, NO or unload, and frees them then. EDIT is refused in live recording, without memory
  and in a project that was never saved; a refusal leaves the knobs and the snapshot that is on as they were.
- A lock plays on its step; an LFO moves around the new value. We record nothing.

## EDIT

- EDIT first puts off the snapshot that is on. A saved place is then set, so the screen and the sound show what will be saved; its knobs count as taken.
- A knob whose value changes joins the snapshot (or changes in it). The 49th goes back at once, with a note.
- **The way back of the kit is EDIT's from its begin** (a bit in its slot byte), so a project save, an unload or a power cut with a saved project loses
  nothing. After such a break nothing is put back by itself: the page says `YES: PUT BACK EDIT n`, and YES there (or a snapshot's key) puts the kit's own
  values back. A break before the first knob leaves nothing to offer.
- YES saves and NO cancels; both give the kit's own values back and leave nothing on. A YES with no knob saves nothing.
- Another pattern: the line says `EDIT n: GO TO A01` and nothing is compared or written. Another project: EDIT ends and writes nothing.
- The live recording test and the selected pattern come from the `sequencer` service (`dk_sequencer_live_recording`, `dk_sequencer_selected_pattern`).

## One numbered action

"Snapshot 1 to 16" is one action with 16 numbers, not 16 actions: a module has at most 16 actions, all modules together 32, and 16 key bindings. `count` of
`dk_action_def` (in the place of `reserved_a`) says how many numbers there are: 0 or 1 is a plain action, `n` gives the numbers 0 to `n - 1` in `index` of `on`
and `off`. One binding, YES + the key group TRIG, serves all of them.

- The packer refuses a key group with more keys than the action has numbers. The package's `fire` refuses a number outside (`DK_E_RANGE`), so a key group that
  the user chose, or a later source, cannot reach the module with another number.
- A module with a numbered action needs runtime 0.21.9: an older runtime reads the word as reserved and would refuse the module with `E_FORMAT`.
- Later, MIDI MAPPINGS shows "SNAPSHOT 1" to "SNAPSHOT 16" as targets (after PR #1674). It needs: `count` in the rows of `CoreApi::actions` (`ActionRow`), so the
  list can show one line for each number; the number in the track bits of the mapping's target byte, which are 0 for an action today (5 bits: 32 numbers); and
  the midi service firing the action with that number as `index`. A mapping saved today reads as number 0, the first one.

## EDIT takes YES and NO: a key mode

The EDIT line is drawn over the firmware's page, and a view over that page gets no keys. So `services/shortcuts`, which sees each key before the firmware, has a
**mode** ([README](../../services/shortcuts/README.md)): a module gives it a constant table of keys and calls, and ends it. The keys of a mode are not actions, so no
list shows them, MIDI cannot operate them and they cost none of the 16 actions. The service takes them only while the firmware's main page is on top, so a menu, a
popup, a question and every module page keep YES and NO.

A taken YES is still the hold key of YES + TRIG. So that YES + TRIG never saves by accident, **YES acts at its release, and only if no snapshot action came
while it was down** (`yes_key`, on the page and in EDIT); the snapshot's action does nothing while EDIT is on.

Follow-up: LEARN's own handling of NO can move to such a mode.

## Saving while a snapshot is on

The firmware saves what is in the kit, also into its autosave (finding 236). So the kit saves what you hear, and the project saves the way back with it. After a
load the snapshot shows as on and the same key puts it off. Power off without a project save keeps the values and loses the way back. A copied pattern or a saved
kit holds the values.

The settings go into the project only (`dk_project_setting_put` of the `project` service), never into the card's settings, from which new projects start. A project that was never saved
takes no snapshot.

## Saved form

Big-endian. One coder for a snapshot and for the way back; it does not ask what kind a knob is.

| Part | Bytes |
| --- | --- |
| knobs of one `(track, module number)` | track 1, module 4, count 1, then the knobs |
| knob | item number as a variable length (a device knob 4, a module's knob 5), value 2 |
| way back knob | item number, the value from before 2, the value we wrote 2 |
| `s1` to `s16` | version 1, groups |
| `w<kit>` | version 1, slot 1, groups; removed when no knob is left in it |

A value that does not decode is an empty snapshot that says so; it never writes a knob. A snapshot has at most 48 knobs, and so has a way back.

### Sizes [I, computed]

All 16 snapshots and the way back of 1, 8 and 32 kits (a snapshot on in that many patterns), with the keys (396 B for the 16, 24 B for each way back). The room
for all settings with the largest effect data: DT2 and DN2 4,711 B with the project file at 16 KB and 21,095 B at 32 KB; Syntakt (no effects) 16,342 and
32,726 B.

| Knobs | Kind | Tracks | One snapshot | One way back | 1 kit | 8 kits | 32 kits |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 40 | device | 1 / 4 / 16 | 247 / 265 / 337 | 328 / 346 / 418 | 4,700 / 5,006 / 6,230 | 7,164 / 7,596 / 9,324 | 15,612 / 16,476 / 19,932 |
| 48 | device | 1 / 4 / 16 | 295 / 313 / 385 | 392 / 410 / 482 | 5,532 / 5,838 / 7,062 | 8,444 / 8,876 / 10,604 | 18,428 / 19,292 / 22,748 |
| 40 | module | 1 / 4 / 16 | 287 / 305 / 377 | 368 / 386 / 458 | 5,380 / 5,686 / 6,910 | 8,124 / 8,556 / 10,284 | 17,532 / 18,396 / 21,852 |
| 48 | module | 1 / 4 / 16 | 343 / 361 / 433 | 440 / 458 / 530 | 6,348 / 6,654 / 7,878 | 9,596 / 10,028 / 11,756 | 20,732 / 21,596 / 25,052 |

A project that is full refuses the save of a snapshot and the press that needs a longer way back.

## Measured [D, emulator, finding numbers in the PR]

- Reading a knob (`object_of` and the value): 4.6 µs on DN2; 1,536 knobs about 7 ms of a UI pass of about 31 ms.
- From YES on EDIT to the line, the UI waits 0.3 s (DT2 0.36 s, DN2 0.48 s, ST 0.30 s): all knobs of all tracks are read once.
- YES + TRIG with the shortcuts service: on and off are called; stock does nothing with it on the main screen, in grid recording (no trig is set), in the SETTINGS
  menu, and the TRIG key does not play its track (live recording records no trig).

## Order of work

1. The device's knobs and the directory's forwarding. 2. Slots, EDIT, on and off, way back, grid page. 3. Opened snapshot, REMOVE, COPY, PASTE, CLEAR.
4. MORPH. 5. FX knobs, Syntakt analog tracks: only once the firmware's setter is proven and agreed; never its FX track, FPGA or timers.

## Follow-ups

- The names of the device's knobs are read in `services/device-knobs` and in `services/midi`. midi can ask the directory (`dk_param_info`) instead of `dk_midi_names`.
- A plain `dk_param_next` list never holds the device's knobs; a pick of a knob for a mapping would start from `dk_device_knobs_first`.

## Open points

- **YES + TRIG while the firmware asks a question** sets or puts off a snapshot: a global binding fires over every stock view. The question itself is not
  answered. A rule in `shortcuts` (no combination that holds YES or NO while a question is on top) would close it.
- The Workbench's list of settings does not learn of a value that is only in the project (`dk_project_setting_put`): that would need a new call of the runtime. No
  module shows such a value there.
