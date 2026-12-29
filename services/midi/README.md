# midi service

A service of the digikit runtime: a control change sets a knob. Step 1 of the design (`docs/design/midi-service.md` on lane `device-model`). Not finished: it has no device test
yet, and it is above the size limit of the step.

## Owns

The mappings of the device (`Mappings`, at most 64), and the count of calls of the MIDI task that are in the firmware (`StockCall`).

## Offers

The calls `dk_midi_list`, `dk_midi_save`, `dk_midi_delete` and `dk_midi_revision` (`<dk/platform/midi.h>`).

## Limits

64 mappings, saved as one value for all projects. A code above 511 is not mapped. A knob of the Trig or MIDI set cannot be mapped.

## Firmware

A patch of the control change entry of the MIDI task's status table (`cf.midi.hook.cc_word`). The service calls slot 13 of the Sound or FX parameter set
(`cf.param.fn.receive_sound`, `cf.param.fn.receive_fx`), in the MIDI task.

## Needs

`core/rows`, for the stock parameter table (`rows_info`).
