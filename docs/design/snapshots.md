# Snapshots

A snapshot keeps the knobs the user chose; a project has 16. **[D]** measured once, **[I]** inferred, **[O]** open.

EDIT, turn knobs, YES: the changed knobs are kept and go back. YES + TRIG 1 to 16 sets a snapshot, the same again puts it off. MORPH moves between two and is not
built yet. The page is the grid of 16. Screens: the stories of `modules/tool/digikit/snapshots` (to do).

## The frame: one interface below, none above

```text
   shortcuts, MIDI mappings, Workbench, scripts
                     |  actions of the module (set snapshot 1 to 16); MORPH later: a parameter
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
  range is used.
- A track has the knobs of its machine type, of its filter type (owner: the first filter owner plus the type, DT2 and DN2 [D]) and the ones every sound has. The
  Syntakt's analog tracks and the FX track are never named.
- `dk_param_next` from `{0, 0}` gives only the modules' parameters, so a module's list does not grow when the service is loaded. `dk_device_knobs_first(track)` gives the
  first device knob and `dk_param_next` goes on from it. `dk_device_knobs_live_kit()` gives a number of the live kit.
- A module gets the service by calling one of these two. A saved id alone does not load it.
- MORPH later needs a parameter that belongs to no track: the directory knows none, a CC maps only to a knob with a firmware row, and the Workbench sets no
  parameter. The ids and the store have room for it.

## The module: `modules/tool/digikit/snapshots`

Owners: `snapshot` (one: its knobs), `knob_list`, `snapshot_store` (project settings), `way_back`, `recall` (pure: what a key press writes, and the new way back),
`edit`, then pages and drawing without decisions. The runtime calls sit behind one table that a host test replaces. Actions "snapshot 1" to "snapshot 16" call the
same path as the keys.

- **A turned knob wins.** Off restores only knobs that still hold the value we wrote. Another snapshot puts the first off and itself on in one pass; a shared knob
  is written once.
- A knob that is not on the track (another machine, a module not loaded) is skipped, kept and counted.
- The way back names its kit. In another pattern the snapshot stays on in the first.
- Knobs are written by the stock setter, flags `(0, 0, 1)`: no step lock, no MIDI out [D, finding 238].
- EDIT compares one track in each UI pass, and the selected track in every pass. It holds the start values of the knobs from EDIT until YES, NO or unload, and
  frees them then. EDIT is refused in live recording.
- A lock plays on its step; an LFO moves around the new value. We record nothing.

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
| knob | item number as a variable length (a device knob 2, a module's knob 5), value 2 |
| way back knob | item number, the value from before 2, the value we wrote 2 |
| `s1` to `s16` | version 1, groups |
| `back` | version 1, reason 1, slot 1, kit 4, groups |

A value that does not decode is an empty snapshot that says so; it never writes a knob. A snapshot has at most 48 knobs. Saving a snapshot reserves room for
the way back, so setting one never fails. A full project refuses the save.

### Sizes [I, computed]

All 16 snapshots and the way back, with 421 B of keys (`digikit/snapshots/s1` and on: 3 bytes and the key each, and 21 for the owner). The room for all settings
with the largest effect data: DT2 and DN2 4,711 B with the project file at 16 KB and 21,095 B at 32 KB; Syntakt (no effects) 16,342 and 32,726 B.

| Knobs | Kind | Tracks | One snapshot | Way back | All |
| --- | --- | --- | --- | --- | --- |
| 40 | device | 1 / 4 / 16 | 167 / 185 / 257 | 253 / 271 / 343 | 3,346 / 3,652 / 4,876 |
| 48 | device | 1 / 4 / 16 | 199 / 217 / 289 | 301 / 319 / 391 | 3,906 / 4,212 / 5,436 |
| 40 | module | 1 / 4 / 16 | 287 / 305 / 377 | 373 / 391 / 463 | 5,386 / 5,692 / 6,916 |
| 48 | module | 1 / 4 / 16 | 343 / 361 / 433 | 445 / 463 / 535 | 6,354 / 6,660 / 7,884 |

At 32 KB every case fits on every device. At 16 KB with the largest effect data, DT2 and DN2 do not hold the largest ones; the save is refused then.

## Measured [D, emulator, finding numbers in the PR]

- Reading a knob (`object_of` and the value): 4.6 µs on DN2; 1,536 knobs about 7 ms of a UI pass of about 31 ms.
- YES + TRIG with the shortcuts service: on and off are called; stock does nothing with it on the main screen, in grid recording (no trig is set), in the SETTINGS
  menu, and the TRIG key does not play its track (live recording records no trig).

## Order of work

1. The device's knobs and the directory's forwarding. 2. Slots, EDIT, on and off, way back, grid page. 3. Opened snapshot, REMOVE, COPY, PASTE, CLEAR.
4. MORPH. 5. FX knobs, Syntakt analog tracks: only once the firmware's setter is proven and agreed; never its FX track, FPGA or timers.

## Follow-ups

- The names of the device's knobs are read in `services/device-knobs` and in `services/midi`. midi can ask the directory (`dk_param_info`) instead of `dk_midi_names`.
- A plain `dk_param_next` list never holds the device's knobs; a pick of a knob for a mapping would start from `dk_device_knobs_first`.

## Open points

- The Workbench's list of settings does not learn of a value that is only in the project (`dk_project_setting_put`): that would need a new call of the runtime. No
  module shows such a value there.
