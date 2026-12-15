# core/input

Presses keys and turns encoders from software: `dk_input_key(code, down)` and `dk_input_turn(encoder, delta)`, imported by name by a run-time module
(`digikit/remote`). Both call the firmware's own panel decoders, the functions the UART packet handler calls, so the events are the ones a real
panel produces.

- **Device-agnostic.** The key code layout and the backend come from the device file (`[input] backend`, `[panel]`). The backend `panel-uart` is the
  panel MCU path of the Digitakt II and the Digitone II; another device with another path adds a backend in `src/cf/input.c`.
- **Anchors by hash.** The two decoders and the literal of the previous-mask table are `cf_func` rules (the cfdb `h_strict` hash), resolved per port.
- **Calls.** Plain C ABI (stack arguments, the result in d0), made with SR masked to 0x2700 from the MIDI task. A key reaches the decoder only when it
  changes the mask of its channel. The UI queue is checked for room first.
- Facts: `docs/findings/58-panel-input-path.md` (marked [D] until a second check).
- **Key subscribers and capture.** The module also owns the firmware's key walker (`cf.input.site.key_event_walk`; the devices that have it): its hook (`src/cf/key-walk.s`) offers each
  key event of the panel, in the UI task before any view, to every one of up to `KEY_SUBSCRIBER_SLOTS` (16, the capacity of the platform table `key_subscribers`) subscribers in slot order (`key_walk.c`).
  A nonzero answer on a new down (a press without the repeat flag; it replaces any entry an up that never came left) is a claim. `KeyCapture` (`key_capture.c`) keeps one Receiver per firmware key index (64): the stock walker (`FIRMWARE`), a subscriber slot,
  a module view of core/ui (`ROUTED`, a cookie that core/ui defines) or `ORPHAN` (the receiver went away with the key down). The up and the repeats of a key go to its receiver, whatever has focus:
  a claimed key is consumed, a routed one is delivered through the function core/ui gave (`key_route_set`), a `FIRMWARE` one goes to the stock walker and no module view takes it. A view that closes
  with keys down gets a synthetic up (`KEY_FLAG_SYNTHETIC`) before its slot is freed (`key_unwind`). A service takes a row of the shared platform table `key_subscribers` (`table_hold_free`, in the UI task)
  and the table clears it when the service stops; the `shortcuts` service does so. The info table `input_keys_info` (`'KEYS'`, version 2; `src/cf/keys_info.h`) publishes the calls, the seams of core/ui, the
  capture table and the counters (`KC_MASKED`, `KC_RANGE`, `KC_ORPHAN`, ...). Tests: `tests/key-capture-host.c` and `tests/key-subscribers-host.c` (run by `tests/key-subscribers.test.ts`: the capture rules, the slots and the walk) and
  `packages/patchkit/tests/key_subscribers.rs` (the hook and the info words of the committed object on the ColdFire core).
