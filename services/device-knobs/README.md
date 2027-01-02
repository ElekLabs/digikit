# The `device-knobs` service

The knobs of a sound track that the device itself has, as the parameter directory knows any other parameter. Design: [snapshots](../../docs/design/snapshots.md).

## Owns

One index of the device's knobs, from a knob to the code of its stock row, read once from the firmware's parameter table (`StockKnobs`). It keeps nothing for a module,
has no record kind and no setting.

## Offers

The store part `DeviceKnobStore`, through which the parameter directory knows the knobs, and two calls. A module asks for the first knob of a track with
`dk_device_knobs_first` and goes on with `dk_param_next`; `dk_param_info`, `dk_param_get` and `dk_param_set` then work as for a knob of a module.
`dk_device_knobs_live_kit` gives a number of the kit whose sounds the calls read. Calling one of the two is what makes the loader load the service.

`dk_device_knobs_replaced` gives the tracks of a kit whose sound the firmware replaced as a whole: a load, paste, clear or undo of a sound, a kit load, and the paste,
clear and undo of a pattern's kit (`stock_writes.rs`, marked for each kit and track in `sound_replacements.rs`, finding 258; an undo marks only the tracks whose sound it changes). A reload does not mark. A mark stays until
`dk_device_knobs_replaced_take`. The marks belong to the project's live stamp (findings 229 and 236): after a load or a New there are none. They are carried over a
reload of the service (its `State` part). Only one module can take the marks, because a take removes them for every reader; `snapshots` is that module.

`dk_device_knobs_live_pattern` gives the selected pattern, and `dk_device_knobs_turn_target` says where a turn of a knob goes now: into the sound, into steps
(live recording) or into the step of a held TRIG, which it does in grid recording only (`turn.rs`, measured on all three devices). `dk_device_knobs_sound_mark`
gives a number of the sound that a track holds, from its machine type, filter type, sound name and kit name (`sound_mark.rs`).

`dk_param_info` says of each knob whether it is a choice (`DK_PARAM_INFO_CHOICE`) from how the firmware turns it (`choice.rs`).

It loads on the Digitakt II, the Digitone II and the Syntakt (tracks 1 to 8). Which knobs a track has are the `[[part]]` entries of its file in `devices/`; where a sound lies is `[sound_knobs]`.

## Limits

At most `KNOBS_MAX` (512) knobs on a device. It takes no table row and claims no pool.

## Firmware

Nine hooks (`ports/fw/project.toml`, `dks/src/hooks.s`, finding 258), each in a task, where the firmware replaces a sound as a whole. Two are the kit library's,
which the Syntakt does not have. No patch. It reads the stock parameter rows through the runtime's copy of the table (`services/device-knob-rows`), the firmware's texts, and the active kit's
Sound of a track (`cf.project.fn.active_kit`, `cf.page.fn.native_track_sound` of `ports/fw`), the selected pattern's index, the live and grid recording tests and the key state. It also reads the feel of a code's encoder (`cf.param.fn.value_class`). It writes nothing: the parameter directory writes.

## Needs

The runtime core's parameter table. No other service.

## Layout

`device_knobs.rs` is the owner (`DeviceKnobs`), over `choice`, `knob`, `knob_index`, `track_knobs`, `label`, `sound_mark`, `sound_replacements`, `stock_writes` and `turn`; `host.rs` is the firmware as it reads it.

```sh
cargo test -p dkrt-svc-device-knobs
pnpm nx:pilot run core/services/device-knobs:build-objects
```
