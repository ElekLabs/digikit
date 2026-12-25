# 241. Where a turn writes a p-lock

**[D]** DT2 1.17 SRC page, image reading and emulator probes reported in [#1058, finding 160](https://github.com/ElekLabs/digikit/blob/79071311a4030761153c022892cae48bf89d1f2a/docs/findings/160-plock-turn-step.md). DN2 1.12 addresses are static matches only. The observations below refer to that experiment.

## Which setter runs?

**[C]** An early reading identified page slot `+0x5c` as the held-trig edit. Logical key `0x10` is TRK. In grid recording, holding trig 1 hit the store in `SoundParameterSet +0x4c` instead. The fixed steps in `MasterPageView` (`0x40075502`) were also a false lead. SRC does not reach it.

| Input on SRC | DT2 path | DN2 counterpart |
| --- | --- | --- |
| Plain turn, with or without FUNC | Page `+0x58` (`0x400696da`) → `SoundParameterSet +0x2c` (`0x4003baa0`) | `0x40063fd6` → `0x4003780e` |
| Held trig | Page `+0x9c` → `+0x98` → `SoundParameterSet +0x4c` (`0x4003a614`) | `+0x4c` at `0x4003640c` |
| TRK | Page `+0x5c` (`0x4006c31a`), all 16 steps in the probe | `0x40066c76` |

The turn has two decisions. The step helper scales the event delta (`+0x10`) using the fine or coarse increment selected by byte `+0x14`. The page turn (`0x4006cb14`) separately checks the FUNC key for the plain setter. It excludes parameter code `0x2c`, which happens to have the same number as the setter offset. On TUNE the invoker (`0x400c9286`, DN2 `0x400cb8ee`) steps through octaves from −60 to +60 semitones and stops at the ends. Other classes can jump to a default or a limit.

The held-trig setter reads the step value (`+0x40`), adds and clamps (`+0x20`), then stores (`+0x44`). TRK also adds and clamps TUNE. It handles code 10 and DEST codes `0x4e`, `0x58`, `0x62` separately. A coarse delta alone cannot reproduce a class step.

## Observing a write

Starting at raw TUNE 16388, two stock FUNC turns with a trig held gave 16796 and 16812 in separate runs. With the branch's experimental class step the result was 19456 (12 semitones above neutral 16384), matching plain FUNC. Without FUNC the edit remained off the octave grid. The [lock test](https://github.com/ElekLabs/digikit/blob/79071311a4030761153c022892cae48bf89d1f2a/runtime/platform/plock-class-step/tests/plock-class-step.device.test.ts) reads the stored value. Turn acceleration affects the size of a plain increment.

[Finding 238](238-set-value-without-page.md) covers the other direction. Calling the base setter with a trig held still writes the base value. Reading that back cannot establish that a lock changed.

An input count can disappear before either setter. The DT2 decoder (`0x4011e598`) discards pending counts when `clock - push_time <= 0x27`. The clock wraps at `0x1000`. With push time zero, two probes 12 ticks after wrap reached the discard path. The stock reference also dropped a plain turn there. Distinguish decoder acceptance from a failed store.

**[O]** Page slots `+0x60` and `+0x64`, live DN2 routing and physical-device behaviour remain unverified.
