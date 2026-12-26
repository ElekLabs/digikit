# The device model, and who uses it

Status: proposed 2026-12-26, for Em. No code. It ties together what exists (`DeviceProfile`, `packages/chain`, [signal path](signal-path.md)) and says where the next things go: MIDI, filters, a crossfader.

## Three questions, three owners

| Question | Answer | Owner | Changes |
| --- | --- | --- | --- |
| What **is** the device? | tracks, stages, openings, limits, pages | the device model: read-only data from `devices/*.toml` | never |
| What is **set up**? | this machine on track 3, this effect on the master | the service that owns it, saved with the project | when the user changes it |
| What **follows** from that? | what the DSP runs, which pages show | pure functions of the two above | worked out, never stored |

One rule follows: **nothing that can be worked out is kept.** There is then no second copy that can be wrong.

## The example: an effect moves from send to master

```text
set up          Ascend: route = master
                   |
device model    opening "master": bus = master, knobs under FUNC+MOD
                opening "send":   bus = return, knobs under FUNC+FX, amounts under FX
                   |
        +----------+-----------+
        v                      v
   schedule                page plan
   the DSP runs it         its knobs move from FUNC+FX
   after the mix           to FUNC+MOD
```

One change, two consequences, and neither knows about the other. `fx` does this today (`page_plan.rs`, `placement.rs`), but where the knobs of an opening belong is written in its code. It is a fact of the device, so it moves beside the opening:

```toml
[[chain.site]]
id = "master"
bus = "master"
pages = ["master"]        # FUNC+MOD

[[chain.site]]
id = "send"
bus = "return"
pages = ["send_fx", "track_fx"]   # its knobs, and the amounts of each track
```

## Three ways to slot in

| Way | Meaning | Examples | One per |
| --- | --- | --- | --- |
| **Take over** | ours runs instead of a stage | a machine, a filter | track |
| **Join** | ours is added at a point between stages | an effect | bus, several in a row |
| **Balance** | one control sets the level of several tracks at the same point | a crossfader | device |

*Balance* is new. It needs no code in the sound of a track: a level at one opening that every track has, and one parameter that says how the levels go. The parameter is reached like any other ([parameter access](parameter-access.md)), so a knob, MIDI or a snapshot can move the crossfader. Not planned; it is here because it tests the model.

## Two kinds of path

```text
CONTROL   sequencer, keys, MIDI  -- start a note, set a value -->  a track
          LFO, snapshot, knob    -- set a value ---------------->  a parameter

SOUND     machine -> filter -> amp -> sends -> master
```

The sound path is the chain. The control side has no order and no buses: whoever wants something asks for one of two things, *start a note on a track* or *set a parameter*. The second is being built. The first is not one thing yet and is settled in the MIDI design.

## Which pattern where

| Part | Pattern | Means |
| --- | --- | --- |
| Services | ports and adapters | rules in the middle, the firmware behind a small trait, a fake in tests |
| Decisions (route, schedule, pages) | pure functions | facts in, answer out; no device needed to test them |
| Screens, on the device and in the workbench | MVVM | the service holds the state, a pure function makes what is shown, the screen draws it and sends back what the user did |

Not MVC: the firmware owns the screen and the keys. No event bus, no base class for services, no framework: each would hide who does what.

## Who may ask whom

```text
module    -> SDK
service   -> device model, system            never another service
decision  -> device model + the set-up it is given     never a service
screen    -> decision                        never the firmware's state on its own
```

The device model asks nobody. It is data and a few questions (`can this track take this?`, `what opens here?`, `where do its knobs go?`), linked into the services that need it. A service pays only for what it asks.

## What changes, and when

1. **With filters** (first need of tracks and stages together): `DeviceProfile` and the chain get one way in, `Device`. The pages of an opening move into the data. `fx` and filters both ask it.
2. **With the MIDI design:** *start a note* gets one owner.
3. **With the workbench picture** (S4): drawn from the same data.

Nothing before that. Built earlier, we would guess.

## How we see that it holds

| Next thing | It should need | If it needs more, the model is wrong |
| --- | --- | --- |
| MIDI | a new service | a change in `machines` or `fx` |
| Filters | a new service, `take over` at the filter stage | a special case in `machines` |
| A new route for effects | one entry in the device data | new code for its pages |
| Crossfader | `balance`, one parameter | code in every machine |
