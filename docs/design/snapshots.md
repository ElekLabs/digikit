# Snapshots

A snapshot keeps the knobs the user chose; a project has 16. MORPH moves between two of them, A and B. **[D]** measured once, **[I]** inferred, **[O]** open.

EDIT, turn knobs, YES: the changed knobs are kept and go back. YES + TRIG 1 to 16 sets a snapshot, the same again puts it off. The page is the grid of 16. YES on a saved place opens it: its knobs by track, where RIGHT removes one. YES on an empty place starts EDIT. The menu of
the page has EDIT, COPY, PASTE and CLEAR; FUNC + REC, STOP and PLAY copy, paste and clear. Screens: the stories `sdk/stories/scenarios/snapshots.c`.

## Rules

These outrank every detail below. Each is one predicate in `src/c/rules/rules.h`; the model test (`tests/model`) checks them after every step of all short and many
long sequences of operations, by its own look at a fake device.

- **A** We write a knob back only while it holds the value that we wrote last, or that the hand turned in this EDIT.
- **B** A value of the user's own (one we have not written) is replaced only by what the user asks for now, never by an older one.
- **C** "Not known" (busy, not decodable, a module not loaded) is never "nothing": then nothing is written and the user reads why.
- **D** After off, and after YES or NO of EDIT, each knob holds what it would hold had there been no snapshot, unless the hand moved it.
- **E** A new sound on a track ends EDIT: that track is not written, the turns of the other tracks go back, nothing is saved.
- **H** A sound that is replaced as a whole has left what is on: nothing writes its track for it any more, and off leaves it alone.
- **F** No key stays taken when EDIT is over, however it ended.
- **G** The saved way back is a whole one. A write that needs more room asks for it before a knob moves, one in two parts has the room of all its later writes,
  and off needs none.

In a full project off always works; a press or a move of MORPH that needs room which is not there moves no knob and says PROJECT FULL, and a MORPH whose way back
is in two parts goes on moving.

### A sound that is replaced

**Decision of the owner.** A sound that is loaded, pasted or cleared on a track, or another kit that is loaded, while a snapshot or MORPH is on no longer belongs to
it. The new sound plays as it was made. Off leaves that track alone and the other tracks go back as before. The next on applies to the new sound. A turned knob, a
rename, a save and a machine or filter type changed by hand change nothing. After an undo of a paste the track stays let go.

**The fact** is `dk_device_knobs_replaced(kit)`: the tracks of a kit whose sound was replaced, as marks that stay until the module takes them
(`dk_device_knobs_replaced_take`) (finding 258). A load, paste, clear and undo of a sound, a kit load and the paste, clear and undo of a pattern's kit mark;
nothing else does. A reload (kit, temporary, track sound, page) does not: it brings saved values back, and rule A judges them. A change of pattern does not: each
kit has its own marks. The marks belong to the project's live stamp, so a loaded or new project has none. A reload of the service keeps them; they are gone with
the power.

**One place takes them** (`snapshot/current_way_back`). The way back of a kit is read there by everything that may write: on, off, another snapshot, a move of
MORPH, EDIT, and CLEAR, PASTE and REMOVE of a place. The marked tracks leave the way back, the way back is saved, and only then are the marks taken. A refusal
writes no knob and keeps the marks; so does a power cut before the take. The timer comes there every 100 ms for the live kit. A look of the page writes nothing.

- The way back loses the knobs of such a track. With no knob left, a snapshot is not on.
- MORPH also keeps the track as left (`let_go`, 2 bytes of its way back): it writes no knob of that track until it is off, also not a knob of A or B that the old
  sound did not have. MORPH stays on, also when it has left all its tracks.

Nothing else is a sign of new content. A way back ends when it is empty, by CLEAR, or with a new project, never by a guess, and a project that is loaded again
while a snapshot is on gives the user's own values back with the same key.

**Known limits, accepted.**
- A knob is reloaded to a saved value that equals what the snapshot set. It looks like the snapshot's, so off writes the value from before the snapshot over it.
  Example: save a knob at 100, turn it, set a snapshot that holds 100, reload.
- A pattern is pasted onto one that has a snapshot on, and that pattern is not selected again before power off: its marks are gone, and after the next start off
  can write the older values into the pasted kit.
- A kit received over SysEx is not noticed.
- The undo of a cleared sequence writes the kit from before the clear back. It counts for each track whose sound differs from the sound of now (a knob of it was
  turned in between).

### The sound of a track, for EDIT

`dk_device_knobs_sound_mark` gives one number of the sound of a track: its machine type, filter type, sound name and kit name. EDIT reads the marks of all tracks at
its begin and at each pass. Another number ends EDIT with `EDIT ENDED: NEW SOUND`. A renamed sound is a new sound.

EDIT has two facts. The mark above also sees a machine, filter type or name changed by hand, which no replaced mark reports. The replaced marks also see a sound or
kit of the same names and types. Either one ends EDIT.

### States in which a rule is not kept

- **A knob that goes back refuses its write and the way back has no place for it** (the 96 are full, for example a snapshot of 48 other knobs takes the place of
  MORPH with more than 48): it keeps what it has and has no way back.
- **A replaced sound that the timer has not seen yet, saved and loaded, or followed by a power cut**: the marks are gone and the way back still names the track.
  Off can then write the older value over a knob that holds exactly what we wrote. This needs a kit that is written while it is not the live one, or a save within
  100 ms.
- **A kit that is written while it is not live** (a pattern pasted onto another one) is marked; the module sees it when that pattern is selected.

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
- MORPH is the first parameter on no track (see "MORPH"). The Workbench sets no parameter yet.

## Code: `modules/tool/digikit/snapshots`

The runtime calls sit behind one table (`device/calls.h`) that a host test replaces. A folder for each concept under `src/c`:

| Folder | Owner | Behaviour |
| --- | --- | --- |
| `rules` | | the invariants as predicates |
| `knob` | a list of knobs and its saved bytes | |
| `way_back` | what is on in one kit: its rules, its saved bytes, and `recall` (what a press writes) | pure |
| `store` | the snapshots and way backs in the project's settings | |
| `snapshot` | on and off; `current_way_back`, where a replaced sound leaves the way back; `work`, the one set of working lists | |
| `edit` | the EDIT, the values of knobs as it saw them, its session (keys and passes) and the device view | |
| `keys` | the key of a snapshot, and the timer between keys (it puts back what waits); `clip_keys`: FUNC + REC, STOP and PLAY never reach the firmware from a screen of the module, press and release | |
| `opened` | an opened snapshot: its keys, its rows by track, the name and value of a knob | |
| `morph` | MORPH | see "MORPH" |
| `menu`, `copy` | the rows of a side panel; what COPY keeps | |
| `page`, `line` | the page of the 16 (with the rows of its menu), `snapshot_screens` (which screen a key goes to and what follows it) and the line over the firmware's page | |

A file named `*_view.c` or `device_calls.c` meets the device. A `*_screen.c` only draws what it is given (`opened/opened_fill.c` makes that from the state). Every
other one is pure.

- **A turned knob wins.** Off restores only knobs that still hold the value we wrote. Another snapshot puts the first off and itself on in one pass; a shared knob
  is written once.
- **One place writes knobs**: `snapshots_carry_out`. The way back's `target` is the record of what we wrote; a write that fails leaves there what the knob still
  holds. MORPH, which will write all the time, goes through it.
- **One way back for each kit** (agreed 31 December). The 16 snapshots belong to the project and can be used in every pattern. Which one is on, and the way back,
  belong to the pattern's kit, and the page shows what is on in the pattern one is in. So a press in another pattern leaves this one as it is. Example: cutoff 40
  in pattern A, set snapshot 1; cutoff 70 in B, set snapshot 2; snapshot 1 again in A gives 40, snapshot 2 again in B gives 70, also after a save and a load.
- A knob that is not there (another machine, a module not loaded) is skipped, counted and kept; with no snapshot on, it is put back as soon as it can be read. A
  way back holds 96 knobs, whatever is on, so that what off could not give back stays whole, also after a snapshot takes the place of MORPH; when a key needs
  room, the knobs that are not there give their places up.
- A way back or a snapshot that cannot be read (busy, bytes of another version) refuses every key that would write, and the page and the line say why.
- The way back is saved before a knob is written, and a knob that goes back stays in it until it has taken its value: after the writes it only gets smaller. A
  project that takes no write refuses the press (PROJECT FULL) and no knob moves; so does a full one a press that puts one snapshot off and another on, when
  both do not fit at once. A full project takes every off: it needs no more room than is there.
- Knobs are written by the stock setter, flags `(0, 0, 1)`: no step lock, no MIDI out [D, finding 238].
- A lock plays on its step; an LFO moves around the new value. We record nothing.

## A change of a saved place

`snapshot/saved_place` owns REMOVE, PASTE and CLEAR. Each names what the screen showed: the project (its slot and name) and the whole place (a stamp of its
bytes). When either is another now, it is refused and nothing changes. The open view reads again when the pattern, the project or the opened place changes.

- All three decide what the knobs get first, then write the place, then the way back and the knobs: a refused write of the place leaves all as it was. A way back
  that takes no write after the place was changed is no refusal: the screen says `SNAPSHOT n STILL ON`, no knob is written, and the key gives the values back.
- **CLEAR and PASTE** of the snapshot that is on in this pattern put it off. Another pattern where that number is on keeps its way back, and off there restores by rule A.
- **REMOVE** of a knob of the snapshot that is on gives that knob alone its value from before, by the way back's rule. The last knob leaves the place empty and
  puts the snapshot off. A knob that is not there now stays in the way back and goes back later.
- A knob's value is shown in knob steps, 0 to 127, also for a knob that the firmware shows around 0. A knob of a module shows its own label: no call gives a
  module's name from a parameter.

## EDIT

- EDIT puts off the snapshot that is on and sets the saved place in one write, so the screen and the sound show what will be saved; its knobs count as taken.
  A refusal writes nothing.
- What changes until YES or NO, by hand or MIDI, however many knobs at once, is the snapshot; NO puts it back as it was.
- The 49th knob is refused with a note: the 48 stay, and the 49th keeps what the hand gave it and belongs to the user. So does a knob that a full project takes no
  way back for.
- A new sound on a track ends EDIT (E). Turned knobs of other tracks go back; nothing is saved.
- **The way back of the kit is EDIT's from its begin** (a bit in its slot byte), so a project save, an unload or a power cut with a saved project loses
  nothing. After such a break nothing is put back by itself: the page says `YES: PUT BACK EDIT n`, and YES there (or a snapshot's key) puts the kit's own
  values back. A break before the first knob leaves nothing to offer.
- YES saves and NO cancels; both give the kit's own values back and leave nothing on. A YES with no knob saves nothing.
- Another pattern: the line says `EDIT n: GO TO A01` and nothing is compared or written. Another project: EDIT ends and writes nothing, also from another
  pattern.
- While a turn goes into a step (live recording, or a TRIG held in grid recording), what changes is the knob's own and not the snapshot's; in live recording the
  line says `EDIT n: RECORDING`. EDIT does not begin in live recording. Outside grid recording a turn with a TRIG held changes the sound, so it is the snapshot's
  [D, emulator, all three devices].
- The two facts that EDIT asks the firmware, where a turn goes and which pattern is selected, come from `services/device-knobs`.

## One numbered action

"Snapshot 1 to 16" is one action with 16 numbers, not 16 actions: a module has at most 16 actions, all modules together 32, and 16 key bindings. `count` of
`dk_action_def` (in the place of `reserved_a`) says how many numbers there are: 0 or 1 is a plain action, `n` gives the numbers 0 to `n - 1` in `index` of `on`
and `off`. One binding, YES + the key group TRIG, serves all of them.

- The packer refuses a key group with more keys than the action has numbers. The package's `fire` refuses a number outside (`DK_E_RANGE`), so a key group that
  the user chose, or a later source, cannot reach the module with another number.
- A module with a numbered action needs runtime 0.21.10: an older runtime reads the word as reserved and would refuse the module with `E_FORMAT`.
- Later, MIDI MAPPINGS shows "SNAPSHOT 1" to "SNAPSHOT 16" as targets (after PR #1674). It needs: `count` in the rows of `CoreApi::actions` (`ActionRow`), so the
  list can show one line for each number; the number in the track bits of the mapping's target byte, which are 0 for an action today (5 bits: 32 numbers); and
  the midi service firing the action with that number as `index`. A mapping saved today reads as number 0, the first one.

## MORPH

SET A and SET B in the menu of the page make a saved place an end; the grid shows `A` and `B`. MORPH in the menu opens its page: a turn of any knob moves the
position (0 is A, 127 is B), YES puts MORPH off and the user's own values come back, NO goes back. Screens: the stories `sdk/stories/scenarios/snapshots.c`.

- A knob of A and B moves from A's value to B's. A knob of one of them moves between that value and the user's own.
- **A turned knob wins** (rule A): at the next move it is marked as left, stays in the way back, and is written no more until MORPH is put off.
- **A choice** (a list or a picker) is at A or at B and switches at the middle, with a dead zone of two steps to either side, so that a controller that
  trembles there switches it once (`morph/morph_blend.c`). What is a choice is the directory's word, `DK_PARAM_INFO_CHOICE`.
- **One thing is on in a kit**: a snapshot or MORPH. Setting one replaces the other in one pass, and a knob of both is written once. The way back of a kit
  with MORPH on holds up to 96 knobs (A and B together) and a mark for each knob that was left; past 1,024 bytes it takes two settings, the second under `x<kit>` or `y<kit>`
  (see "Two parts").
- SET A or B, and CLEAR, PASTE, REMOVE or EDIT of an end, put MORPH off first in the live kit. Another pattern with MORPH on keeps its way back, and its next
  move brings it to the ends as they are then.
- A, B and the position belong to the project (setting `ab`). The position of MORPH is written to the knobs once in a UI pass, only when it moved, and only
  the values that changed. While EDIT runs, a move is dropped.
- Owners: `morph/morph` (on, move, off, the ends), `morph_plan` (what a position writes, pure), `morph_blend`, `morph_choice`, `morph_knob` (the parameter),
  `morph_page` (keys and words, pure), `morph_screen` (draws), `morph_view` (the pass of the UI).

### MORPH is a parameter on no track

The module declares a setting, `morph`, that names its word (`.arg`). The parameter directory reads and sets the word, limited to the declared range, with the
scope `DK_PARAM_SCOPE_MODULE` and no firmware call, and lists it like any parameter. So a script and the Workbench can move it as a knob, and the module
acts on it in its next pass. A module with such a setting needs runtime 0.21.11. The midi service lists these settings after the actions: LEARN ACTION offers
MORPH, and the control change that it takes moves it (the MIDI task keeps the latest value, the UI task sets it). The system package grew by 464 bytes.

### Choices

- A module's knob: the row template on/off, play or sample slot, or a glyph with one picture for each state (`runtime/core/parameters/src/choice.rs`). PR
  #1668 brings this rule to `dkrt_sdk::choice`, which also knows offered options: then `choice.rs` only calls it.
- A knob of the device: the firmware's own feel of its encoder. A knob that holds after each step (a list, a picker, on or off), one whose range is at
  most one unit, and one that the firmware holds no feel for, is a choice (`services/device-knobs` `choice.rs`, [finding 253](../findings/253-stock-knob-choice-feel.md)).
  One rule for the three devices. A few ordered numbers turn in steps too (slice grid, bars, algorithm): they switch once, and do not move in a line.

## EDIT takes YES and NO: a key mode

The EDIT line is drawn over the firmware's page, and a view over that page gets no keys. So `services/shortcuts`, which sees each key before the firmware, has a
**mode** ([README](../../services/shortcuts/README.md)): a module gives it a constant table of keys and calls, and ends it. The keys of a mode are not actions, so no
list shows them, MIDI cannot operate them and they cost none of the 16 actions. The service takes them only while the firmware's main page is on top and no other key is held,
so a menu, a popup, a question, every module page, FUNC + YES and TRIG + YES go to the firmware.

A taken YES is still the hold key of YES + TRIG. So that YES + TRIG never saves by accident, **YES acts at its release, and only if no snapshot action came
while it was down** (`yes_key`, on the page and in EDIT); the snapshot's action does nothing while EDIT is on.

**While the firmware asks a question** (its confirm or choice window), no shortcut that holds or presses YES or NO fires. What is on top is read at the press
of the hold key, so a YES that answers the question does not then set a snapshot.

Follow-up: LEARN's own handling of NO can move to such a mode.

## Saving while a snapshot is on

The firmware saves what is in the kit, also into its autosave (finding 236). So the kit saves what you hear, and the project saves the way back with it. After a
load the snapshot shows as on and the same key puts it off. Power off without a project save keeps the values and loses the way back. A copied pattern or a saved
kit holds the values.

The settings go into the project only (`dk_project_setting_put` of the `project` service), never into the card's settings, from which new projects start. A project that was never saved
takes no snapshot.

## Memory

One set of working lists (`snapshot/work`) serves every key and pass; the module has about 8.6 KB of static memory. EDIT holds the values of all knobs of all
tracks in the module arena.

The module file is 37.5 KB, the same on the three devices [D, 1 January]; it was 21.4 KB before the opened snapshot and the changes. Of the 16.1 KB more: code
12.3 (the SDK's detail list and its parts 4.7, the opened snapshot 3.7, REMOVE, COPY, PASTE and CLEAR with the screens' keys 3.9), relocations 2.7, texts and
tables 0.8, imports 0.3. Nothing is in it twice. `config/size-budget.json` has no limit for a module, and only who uses the module loads it.

**Follow-up:** the detail list, the scroll text and the key caps (4.7 KB with their parts) are compiled into two modules now, `midi-mappings` and this one. From
the third user on they are worth a shared home.

## Saved form

Big-endian. One coder for a snapshot and for the way back; it does not ask what kind a knob is.

| Part | Bytes |
| --- | --- |
| knobs of one `(track, module number)` | track 1, module 4, count 1, then the knobs |
| knob | item number as a variable length (a device knob 4, a module's knob 5), value 2 |
| way back knob | item number, the value from before 2, the value we wrote 2 |
| `s1` to `s16` | version 1, groups |
| `ab` | version 1, A, B, position 2 |
| `w<kit>` | version 1, slot 1 (17: MORPH), for MORPH 12 bytes of left marks and 2 of left tracks, groups; removed when no knob and no left track is in it |

### Two parts

A setting holds 1,024 bytes; the longest way back has 1,456 (96 knobs, each in a group of its own, with the longest item numbers; a compile-time check holds the
two settings to it). Then `w<kit>` holds the first 1,024 and `x<kit>` or `y<kit>` the rest. A new rest goes under the key that `w<kit>` does not name, so one
write, of `w<kit>`, takes the old pair to the new one.

Both keys hold a setting of 434 bytes (the length of the rest, the rest, zeros), asked for before the first knob moves: every later write is over a setting of its
own size, which a full project takes. A project gives up 918 bytes for it (two of 434 bytes with their keys) [I, computed] for each kit whose way back is in two
parts. Both go as soon as the way back fits one part or is empty; one whose removal was refused is read by no one, and the next such write of the kit removes it.

Only a way back of MORPH, what its off could not give back, and what a snapshot that took its place could not give back reach two parts. What off keeps is never longer than the saved one. The model test builds the store
with small parts (`SNAPSHOT_STORE_PART`), so that the rules are checked over two parts too.

A value that does not decode is an empty snapshot that says so; it never writes a knob. A snapshot has at most 48 knobs; a way back has at most 96.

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

1. The device's knobs and the directory's forwarding. 2. Slots, EDIT, on and off, way back, grid page. 3. Opened snapshot, REMOVE, COPY, PASTE, CLEAR (done).
4. MORPH (done). 5. FX knobs, Syntakt analog tracks: only once the firmware's setter is proven and agreed; never its FX track, FPGA or timers.

## Follow-ups

- The names of the device's knobs are read in `services/device-knobs` and in `services/midi`. midi can ask the directory (`dk_param_info`) instead of `dk_midi_names`.
- A plain `dk_param_next` list never holds the device's knobs; a pick of a knob for a mapping would start from `dk_device_knobs_first`.

## Open points

- **A pass of MORPH is long** [D, emulator]. With 88 knobs on the Syntakt it is about 3 million instructions, interrupts included (finding 253). No note start
  moves. What is left is mostly the firmware's own write of each knob and the labels that are built for each read, write and `dk_param_info`.
- A stock knob that turns in steps switches once under MORPH, also when its values are numbers (see "Choices").
- One event of an encoder carries at most 30 detents in the emulator [D]: a fast turn on the page of MORPH moves in steps of that size.
- The Workbench's list of settings does not learn of a value that is only in the project (`dk_project_setting_put`): that would need a new call of the runtime. No
  module shows such a value there.
