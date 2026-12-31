# machines service

A service of the digikit runtime that adds machine types at run time. A module declares its machines, parameters and pages in tables (docs/design/parameter-table.md); the
service lowers them to machine, parameter, page, click-action and native-page records, which become rows of the
firmware's registry and of the platform tables, the machine's voice rows are published to the DSP (or to the peer CPU), and the encoder click on a machine page runs a module's
callback. It also plans the sticky type numbers. Layout and rules follow `services/shortcuts/README.md`; this file lists what is specific here.

Two crates:

- `services/machines` (`dkrt-svc-machines`, `no_std`): the rules, over `CoreApi` and `Fw`, so that every rule has a host test over `FakeCore` and `FakeFw`.
- `services/machines/dks` (`dkrt-svc-machines-dks`): the service file `machines.dks`. One crate builds both objects of `module.toml`: the file for the DSP devices (Digitakt II and Digitone II, one file that chooses at run time), and the file for the Syntakt (the cargo feature `peer-audio`).

## The crate

The owner is `Machines` (`machines.rs`): private parts, and `Provider`, `Ticker` and `Describe`. Its fields are `reg` (RegState), `builder`, `clicks` (ClickQueue), `glyphs`, `steps`, `parking`, `applied`, `numbers` (TypeNumbers), `voices` (Voices), `pages` (PageTable) and, with `peer-audio`, `peer_voices`.

Each concept has a folder; the parts that most others read stay at the top. Why the folders are these: [machines structure](../../docs/design/machines-structure.md).

```text
machines.rs      the owner; machines/ holds its `impl` blocks: carry.rs exports and imports its state over a reload, records_part.rs the `Records` part (begin, commit, check, apply), dsp_part.rs the `DspPart`
registry.rs      the registry helpers (`mach_owner`) and the glyph table type of the parameter rows
published.rs     what the MODULES reply reads, published by whoever changes a machine or voice row
parameter_store.rs  `ParameterStore`: the knobs of the modules' machines as parameters
module_report.rs the MODULES reply: the voice rows a module owns, the guard's fault count, the types
declared/        a module's machines as the service takes them (`OpenCollection`, `Collection`, `declare`, `lower`, the commit)
type_numbers.rs  `TypeNumbers`, the owner of the sticky type numbers (its table is DKRT_ASSIGN); type_numbers/:
  carry.rs         the bytes a reload hands to the next copy
  type_tables.rs   the whole row of `machine_types` for a type, and the per-type tables behind it
machine_list.rs  the machine list the firmware's list getter returns (`MachineList`); machine_list/:
  image_table.rs   the registry words of the image's `rows_info` (core/rows), bound into DKRT_MF_TAB
  selection_view.rs  the machine selection view
module_records/  a module's records arrive and leave
  records.rs       the free `validate`, which `patchkit-tools records --problems` calls
  check.rs         the load check (check/)
  record_rules.rs  the record rules
  apply.rs         `attach` (the rows of a module) and the walk's state `Applied`
  unload.rs        what a module's stop gives back
  parking.rs       the placeholder of an absent number (park, hold, release)
native_words/    words 29 and 30 of a sound as two more places of a machine's parameters (Digitakt II)
  places.rs        `Places`, the one rule for where each parameter of a machine is: a knob position or a word
  record_slot.rs   the `slot` word of a parameter record on a word, with its machine
  table.rs         `NativeWords`, the owner of the table the hooks of the frame builder's interrupt read (DKRT_NATIVE_WORDS)
choices/         the parameters that are a list or a picker: the voice takes them whole
  rule.rs          `is_choice`, told from the declaration
  words.rs         `ChoiceWords`, the owner of the table of each type's choice words (DKRT_CHOICE_WORDS); words/copy.rs is the copy of the frame builder's interrupt
  rows.rs          `MirrorRows`, the smoothed rows of a device and where a track's type is
voices/          what the DSP or the peer CPU plays
  voices.rs        `Voices`, the owner of the voice rows and the declared ranges
  voice_rows.rs    the voice rows and their verbs (fields private)
  voice_ranges.rs  the declared range of each machine's words, for the peer voice host
  voice_faults.rs  the machine guard (DKRT_GUARD)
  dsp/             `Voices` methods by behaviour: the steps of the DSP loader (admit, claim, lookup, placeholder, check)
  peer_voices.rs   the voice host of a peer-CPU device (peer-audio, and host tests)
controls/        what the user does with keys and encoders
  click_queue.rs   the click state of the machine page (click_queue/: detector, action)
  held_keys.rs     the mode and step keys held during a turn
  key_capture.rs   the key capture
  knob_turns.rs    the turn of a module's parameter row by its declared range
  row_gate.rs      what a turn may do on a track past the machine tracks
device/          facts of the device the service is built for
  device_profile.rs  the device's profile
  service_device.rs  the click id of encoder A and the track count of each device (service_device/tables.rs is generated)
  machine_tracks.rs  the tracks that can hold one of our machines
native_page/     the native callback pages: `PageTable`, the frame, the clipped canvas, the dots, draw, overlay and turn;
                 firmware only through the traits `View`, `Surface`, `Stock` and `Content` (fake_firmware.rs)
  source_pages.rs  the page count of the source view (finding 220)
  source_knob.rs   the parameter code of a source view's knob
  machine_type.rs  which machine the page shows: asked of the firmware, or read from the selected sound
  track_machine.rs what a page may do on a track past the machine tracks
```

Unit tests sit beside the code (`<file>/tests.rs`). `tests/` holds the tests that cross the crate: `contract.rs` (the shared service suite), the cases of one part
(`dsp_checks.rs`, `list_rebuild.rs`, `native_pages.rs`, `page_rows.rs`, `parking.rs`, `placeholder.rs`) with their example machines and images in `fixture/`, `artifact_packed_machines.rs` (the contract of every module with a machine table, over its packed file; it reads `dist/`), `state.rs` (the owner), `file.rs`
(the file's code over the cell), `records.rs`, `collection.rs`, `assign.rs`, `carry.rs`, `key_capture.rs`, and the device tests in `device`, `ext-facts`, `lifecycle`, `native-page`,
`roundtrip`, `rows` and `voice`.

## Words 29 and 30

A device can offer words of a track's sound that have no knob position (`[machines] native_words` of its device file; the Digitakt II: 29 and 30, finding 253). A machine
with more parameters than the knob positions before the level puts the next ones there, when a voice of its own plays it (a machine that plays the stock sample keeps its
sample number in those words). A machine that fits the knobs keeps the places it always had. A parameter on a word is saved, locked, moved by an LFO and copied by the
firmware; it has no MIDI CC or NRPN, and its value is not clamped for the voice.

Four tables stay named statics of the crate, each with its reader:

| Static | Reader |
| --- | --- |
| `DKRT_ASSIGN` (`type_numbers.rs`) | device tests by symbol (`machines-kit`, `fx-evidence`); only `TypeNumbers` holds a reference to it |
| `DKRT_GUARD` (`voice_faults.rs`) | the MODULES reply (`Describe`), on another task than the poll that writes it |
| `DKRT_MF_TAB` (`image_table.rs`) | the assembler hooks (the `T_*` offsets of `hooks-*.s`) |
| `DKRT_NATIVE_WORDS` (`native_words/table.rs`) | the hooks of `hooks-dt2.s`: the two gates of the frame builder and the parameter code of words 29 and 30 |
| `DKRT_CHOICE_WORDS` (`choices/words.rs`) | `dks_copy_choices`, the hook at the end of the frame builder's smoother (`hooks-choices.s`) |

`Describe::describe` (`module_report::describe`) gives the five words of the MODULES reply for a module record. It has no `&self` and never enters the owner, because the command handler may ask
while the UI task is inside a call of the owner. It reads the view that the owner publishes (`published::publish`) and `DKRT_GUARD`. A module with no voice row, no type and no fault gets no word.

Without an owner (before `init` made it, after `fini`) the file's calls answer the neutral way: `dk_machine_page_set_turn_scale`
answer `E_STATE`, the key hook passes the event and the turn hook consumes nothing. A failed `start` (no usable `rows_info` for the device) leaves nothing: the file is refused with
`E_NO_REGISTRY`. ColdFire rule: an if chain, not a `match` on dense integers, in code that runs on the device.

State carry: over a reload the owner exports the sticky map and the machine rows that read MISSING; the next copy takes the map for its first plan of numbers and holds those rows again in
`import`. Bytes that do not parse change nothing.

## Retired options

A list parameter can declare the options its knob offers and those that are retired (`offered`, `retired` and `depends` of `dk_parameter_def`).
`Options` (`controls/knob_turns/options.rs`) owns the rule: a retired value plays and is shown, a step goes on from its successor, and the first turn of a
parameter that depends on the list gives the list its successor and each dependent its default in the sound.

## Rows

The service opens the platform tables `machine_param_rows` and `machine_types` in `start_in` (`RowTable::open`) and writes a row only through its table. The table owns the bytes of a row and
who wrote and who leases it.

- Parameter rows: `lower_param_row` builds the bytes of the table row and the registry row of `core/rows` behind it; `RowTable::add_at` leases the row to the module. A module's stop vacates its rows.
- Machine rows: `type_tables::lower` builds the whole row of `machine_types` (the machine row of `core/rows` and the per-type tables behind it); `add_at` puts it at the type's number. The
  placeholder of an absent number is a row the service holds: `park` when the module that had the number stops, `hold` at a boot where the sticky map holds a number nobody loaded, `release` at the
  end of a reload. The voice rows stay off the table.
- Pools: `param_rows` and `page_rows` take their limit from the bound table (`table:machine_param_rows`, `table:page_rows`; 0 on a device without the table). `types` is limited by
  `profile:machine_type_rows`, `voice_rows` by `profile:machine_rows`.
- The owner of each machine row is the machine-type table's consumer (`registry::mach_owner`).

## The file (`dks/`)

```text
src/lib.rs           the two `service!` calls (the DSP devices; `peer-audio`) and the module list
src/gen_hooks.rs     generated by `patchkit gen` from the [[hook]] entries of dks/module.toml: the entries and `hook_words()`
src/hooks.rs         includes the assembler files into one object
src/hooks-*.s        the hooks: -common (page entries), -dt2, -dn2, -click (key and turn), -draw, -pages (the peer file's own entries)
src/fw.rs            the firmware calls, the page's key and turn entries, and the three exports
src/native.rs        the native pages over the firmware: the view, the stock draw routines, the content's callbacks, the `dks_native_*` entries the page hooks call
src/source_pages.rs  the source view's live page count over the firmware, and the capacity patch
src/playhead.rs      the playhead follower of the visible native page; clock.rs the block clock
src/gen_exports.rs   generated: the list of the exports
src/glyph.rs         the knob method of the Sound class (a patch of four bytes)
tests/               image.rs (the registry words and the assembler offsets)
```

The hooks are listed once, in `dks/module.toml` `[[hook]]`; `devices` says where a hook installs. `patchkit gen` writes `gen_hooks.rs`: one extern entry for each distinct `entry` (an empty function
on a host build) and `hook_words()`, which `service!` takes as `hooks = [..gen_hooks::hook_words]`. The object built with the feature `peer-audio` (`[[object]] features`, `devices = ["st"]`)
has its own `hook_words()` with the hooks that are for `st`; the other has the hooks that are for another device. The aliases of the assembler files are the `[object.externs]` of the two objects.

The page hooks call `dks_native_draw`, `dks_native_overlay`, `dks_native_code`, `dks_native_page_count` and `dks_native_descriptor`, which look the page up in the owner and clone it out before its
callbacks run (a callback may call back into the file). A page's descriptor holds the address of its own name, so the table stays where the owner is made and is never moved once it has pages.
The clipped bitmap is a static (6.8 KiB, too big for a UI stack). The machine type of the selected sound comes from the copy of the stock type reader when the image has one (`rows_info` word
`READER_REAL`), else from the firmware's current-track type function (`native_page/machine_type.rs`, both ways behind one trait).

The image keeps the type reservation and the dispatch of a type, and the remembered machine selection view. The machine list getter is replaced by the service's (`mf_list_getter`), which builds the
list from the stock order and the rows; `selection_view` builds the list again at `reload_done` and at `stop`.
