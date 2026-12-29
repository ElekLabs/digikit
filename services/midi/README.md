# midi service

A service of the digikit runtime: a MIDI control change sets a knob. It is step 1 of the design (`docs/design/midi-service.md`). It has no screen.

## Owns

- The mappings of the device (`Mappings`, `src/mappings.rs`): 64 records of 16 bytes. A record is the `dk_midi_mapping` that a module gives, and it is the saved form.
- The count of the calls into the firmware that are not yet complete (`StockCall`, `src/stock_call.rs`).

`src/route.rs` decides what a message does. `src/midi.rs` finds the knobs in the UI task.

## Offers

The calls `dk_midi_list`, `dk_midi_save`, `dk_midi_delete` and `dk_midi_revision` (`<dk/platform/midi.h>`). The mappings are saved for all projects, as one value.

- A mapping sets a stock knob (its code) or the knob of a module (its `dk_param_id`). The range `from` to `to` can be inverted.
- More than one mapping can answer one message.
- A message that sets a knob does not go to the firmware. All other messages go to the firmware with no change.
- A mapping stays saved while its module is not loaded, or while the track has a different machine. Then it does nothing, and the message goes to the firmware.
- In live recording, the step gets a lock. A mapping also works while FUNC is held. The service sends no MIDI.
- **RECEIVE CC/NRPN** of the firmware has no effect on the mappings. A mapping is a function of digikit, not of the firmware.

## Limits

- 64 mappings. A firmware code above 511 cannot be mapped.
- A knob of the Trig set or the MIDI set cannot be mapped (`DK_E_UNMAPPABLE`).
- On the Syntakt, only tracks 1 to 8 can be mapped.
- A stock knob of a machine needs that machine on the track. On the Syntakt this rule is not checked against the firmware for each knob.
- A saved value of a later version stays in the store. It is not used, and nothing is saved over it.

## Firmware

- A patch of the control change entry in the status table of the MIDI task (`cf.midi.hook.cc_word`). The leaf is in `dks/src/hooks.s`.
- A call of slot 13 of the Sound or FX parameter set (`cf.param.fn.receive_sound`, `cf.param.fn.receive_fx`), in the MIDI task.
- The stock parameter table, through `rows_info` of `core/rows`.

A module can go while a mapping names one of its knobs. The core asks `can_detach` before the rows of a module go, on each way out, and the service then stops the use of all
module knobs. It finds them again in the UI task.

## Needs

`core/rows`. No other service: the core gives the code of a module knob (`CoreApi::parameter_code`).
