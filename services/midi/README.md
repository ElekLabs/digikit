# midi service

A service of the digikit runtime: a MIDI control change or NRPN sets a knob, and a control change, NRPN or note runs an action of a module. It has no screen: a module makes a mapping, or starts LEARN and the user makes it on the panel.

## Owns

- The mappings of the device (`Mappings`, `src/mappings.rs`): 64 records of 16 bytes. A record is the `dk_midi_mapping` that a module gives, and it is the saved form.
- LEARN: its lifecycle (`Learn`, `src/learn.rs`), the keys that it reads (`HeldKeys`, `src/held_keys.rs`) and the control change that it waits for (`ControlWord`, `src/control_word.rs`).
- The count of the calls into the firmware that are not yet complete (`StockCall`, `src/stock_call.rs`).

`src/source.rs` reads a message: which control moved and its value, with one reader for each kind of source (`source/`). `src/route.rs` decides what a control does, and `Presses` (`src/mappings/presses.rs`) keeps the state of the source of each action. `src/midi.rs` finds the knobs in the UI task and connects the parts of LEARN.

## The record

| Bytes | Field | Contents |
| --- | --- | --- |
| 0, 1 | `number` | the control change or note number, or the NRPN number (MSB times 128 plus LSB) |
| 2 | `source` | kind in the high 4 bits (0 empty slot, 1 control change, 2 NRPN, 3 note), channel in the low 4 bits |
| 3 | `target` | kind in the high 3 bits (1 stock knob, 2 module knob, 3 action), track in the low 5 bits (0 for an action) |
| 4, 5 | `from`, `to` | the value range |
| 6, 7 | `code` | the firmware code of a stock knob |
| 8 to 15 | `param` | the knob or action of a module, or the check of a stock knob |

The 64 records are one setting of 1,024 bytes, `midi.map`. It has no version byte: a different layout takes another key. A record that is not valid (damaged, or of a later
version) stays in its slot, does nothing, and can be deleted.

## Offers

The calls `dk_midi_actions`, `dk_midi_list`, `dk_midi_add`, `dk_midi_change`, `dk_midi_delete` and `dk_midi_revision` (`<dk/platform/midi.h>`). The mappings are saved for all projects.

- A mapping sets a stock knob (its code) or the knob of a module (its `dk_param_id`). The range `from` to `to` can be inverted.
- A mapping can move a setting of a module, a parameter on no track such as MORPH of `digikit/snapshots`. Its target is a module knob with track 0. The MIDI
  task keeps the latest value of each mapping and the file's tick gives it to `dk_param_receive`. `dk_midi_actions` lists these settings after the actions, so
  LEARN ACTION offers them, and `dk_midi_learn_action` of one makes a knob mapping that a control change or an NRPN moves.
- A mapping can run an action of a module (its `dk_param_id` is the hash of the module id and of the action id). A note on, or a control change or NRPN that goes to
  the upper half, runs it as a press and a release, in the UI task. The file's tick runs it (`dks/src/tick.rs`), outside the service's owner, so the action can call
  the service. More than one hit before the next UI pass runs it once. A hit is dropped when its mapping changes, is deleted or loses its action before that pass. While the module of the action is not
  loaded, the message goes to the firmware.
- A note with a mapping does not sound. Its note off is taken only when its note on was: a note that was down when the mapping came is released by the firmware. A
  mapping that is changed or deleted while its note is down leaves the note off to the firmware, which then releases a note that it did not start.
- **NRPN** is read as the firmware reads it: control changes 99 and 98 name the number in any order and clear the data, 6 and 38 give the data and the fine data, a
  number with 127 in a half is none, and there is no time-out. 99 and 98 always go to the firmware; 6 and 38 are taken only for a mapped number. With the full range
  the data is the knob's value and the fine data its fraction. Control changes 101 and 100 choose an RPN: the chosen NRPN ends, and the data moves no mapping until
  the null number.
- With no NRPN or RPN chosen on the channel, control changes 6, 38, 96 and 97 are sources like all others. 98 to 101 are no sources (`is_selector`,
  `src/source/nrpn.rs`): a saved mapping of one stays in the list and does nothing.
- More than one mapping can answer one message.
- A message that sets a knob does not go to the firmware. All other messages go to the firmware with no change.
- A mapping stays saved while its module is not loaded, or while the track has a different machine. Then it does nothing, and the message goes to the firmware.
- The list gives each used slot with its state: works now, not there now, or unknown. 
- No write changes or removes a mapping that its caller did not see. A slot is used again after a delete, so no call writes by slot number:
  - `dk_midi_add` takes an empty slot. A mapping with the same channel, CC number, track and knob that is there already stays as it is, with its range, and its
    slot is the answer.
  - `dk_midi_change` and `dk_midi_delete` name the row that the caller saw, and the service compares it with the slot before it writes (`DK_E_CHANGED`; only the slot
    and the record count). A change to the channel, CC number and knob of another mapping is refused (`DK_E_EXISTS`).
  - The compare and the write are one call of the UI task, which is the only writer; the settings store takes the value in memory, so no other work comes between.
- In live recording, the step gets a lock. A mapping also works while FUNC is held. The service sends no MIDI.
- **RECEIVE CC/NRPN** of the firmware has no effect on the mappings. A mapping is a function of digikit, not of the firmware.

## LEARN

`dk_midi_learn_start`, `dk_midi_learn_stop`, `dk_midi_learn_show`, `dk_midi_learn_state` and `dk_midi_names`. While LEARN is on, the light of NO blinks (the Syntakt has no known light of
NO). The user pushes a data knob, and the firmware does not get the push. A push with FUNC, a TRIG key or any other key held stays the firmware's. Then the next control change of a controller saves the mapping, and LEARN waits for the next
knob. LEARN takes an NRPN at its data, with the whole number. It does not take CC 120 to 127 (the mode messages); a module can still save a mapping with them. When LEARN takes an NRPN, the data that follows it is kept from the firmware, until another control change comes on that channel. `dk_midi_learn_action` starts LEARN for an action: the next control change, NRPN or note is its source. A tap of NO stops LEARN, and so do 30 seconds without a push or a control change. LEARN also ends when what shows it has not asked (`dk_midi_learn_show`) for one second: it is gone then, however it went, and LEARN must not take knobs unseen. `dk_midi_learn_state` only reads. Both give a mark of the open parameter page, with which the screen sees a change of page. A push is refused with a reason when no parameter page is open (a menu, a list or
a popup is over it), when the track cannot be set, and when the knob cannot be mapped.

## Limits

- 64 mappings. A firmware code above 511 cannot be mapped.
- A knob of the Trig set or the MIDI set cannot be mapped (`DK_E_UNMAPPABLE`).
- The send knob of Ascend cannot be mapped, because its code has no stock parameter row and no module parameter (no `dk_param_id`).
- On the Syntakt, only tracks 1 to 8 can be mapped.
- A stock knob of a machine needs that machine on the track. On the Syntakt this rule is not checked against the firmware for each knob.

## Firmware

- A patch of the control change entry in the status table of the MIDI task (`cf.midi.hook.cc_word`). The leaf is in `dks/src/hooks.s`.
- A call of slot 13 of the Sound or FX parameter set (`cf.param.fn.receive_sound`, `cf.param.fn.receive_fx`), in the MIDI task.
- The stock parameter table, through `rows_info` of `core/rows`.
- LEARN: a row of the table `key_subscribers` of `core/input`, the view stack and the classes of the parameter pages, the track and the code of a page's knob, and the
  pulse of one light (finding 250).

A module can go while a mapping names one of its knobs. Right before the rows of a module go, on each way out, the core calls `let_go` on every service. The service
then stops the use of all module knobs, and the core waits while a call of the MIDI task is still in the firmware. The service finds the knobs again in the UI task.

## Needs

`core/rows`. No other service: the core gives the code of a module knob (`CoreApi::parameter_code`).
