# A restored snapshot reads its LEDs dark

Marks: **[D]** measured once (DN2 1.12, zero DSP, 2026-12-02), **[O]** open.

## Result

- The controller contract test `tests/emulator-contract/boot-restore.device.test.ts` loads one card by `start: cold` and by `start: snapshot`. The ColdFire state digest (`state.digest` with `arch`), the instruction count at ready and the OLED frame hash are equal at ready and one emulated second later. `leds.get` is not: the cold boot reads the panel's lit state (`01010101...71...`), the restore reads all dark (`00000000...`), and one emulated second on the guest does not change that. **[D]**
- The LED state a host sees after a restore is therefore not the state of the cold boot, although the guest state is. Either the LED outputs sit in host state that the snapshot does not carry, or the firmware rewrites an LED only when it changes. Which is **[O]**; the Workbench panel after a resumed card is the visible effect.
- The contract test asserts the digest and the frame and leaves the LEDs out until this is decided.
