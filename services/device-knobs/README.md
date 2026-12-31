# The `device-knobs` service

The knobs of a sound track that the device itself has, as the parameter directory knows any other parameter. Design: [snapshots](../../docs/design/snapshots.md).

A module asks for the first knob of a track with `dk_device_knobs_first` and goes on with `dk_param_next`; `dk_param_info`, `dk_param_get` and `dk_param_set` then work as
for a knob of a module. `dk_device_knobs_live_kit` gives a number of the live kit. Calling one of the two is what makes the loader load the service.

It loads on the Digitakt II, the Digitone II and the Syntakt (tracks 1 to 8). The facts of a device are `[sound_knobs]` of its file in `devices/`.

```sh
cargo test -p dkrt-svc-device-knobs
pnpm nx:pilot run core/services/device-knobs:build-objects
```
