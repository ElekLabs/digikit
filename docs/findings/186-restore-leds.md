# A restored snapshot read its LEDs dark

Marks: **[D]** measured or read once (DN2 1.12, zero DSP, 2026-12-02), **[C]** corrects the open question below.

## Result

- The controller contract test `tests/emulator-contract/boot-restore.device.test.ts` loads one card by `start: cold` and by `start: snapshot`. The ColdFire state digest, the instruction count at ready and the OLED frame hash were equal. `leds.get` was not: the cold boot read the panel's lit state, the restore read all dark, and one emulated second did not change that. **[D]**
- Cause: the LED values are not guest state. `leds.get` reads `PanelLeds` in `packages/emulator/boot/src/panel_leds.rs`, a host decoder of the panel records the firmware sends on UART8. The firmware writes an LED only when it changes, so after a restore nothing re-sent the lit state. The snapshot saved the decoder only for the `PackedStates` protocol (`is_stateful`); the `Indexed` protocol (DN2, DT2) was left out. **[D]** (read in the code; the contract test shows the effect)
- Fix: `PanelLeds::snap_save` and `snap_load` now run for every protocol (the `LEDS` section of the machine snapshot) and also carry the partly received record. `SNAPSHOT_FORMAT` is 2 and is now part of the ColdFire-only snapshot file name (`-f2`) and of the coupled pair key (`patched_pair_key`), so stored snapshots miss once; before this the constant was in no key. A snapshot without the `LEDS` section (the acceptance ready directories) still loads, with the decoder as it was. The contract test asserts `leds.get` (`leds`, `rgb`) at ready and a second later, cold against restored. **[D]**
- Not checked by a second agent against image bytes; the claim is about host code and the contract test, not firmware.
