# The signal path: Elektron's, ours, and where they meet

Status: **design for Em's review, 2026-12-21. Nothing is built.** It builds on the [signal chain model](../plans/signal-chain-model.md) (`packages/chain`) and serves Phase 5 (filters) of the [extensible architecture plan](../plans/extensible-architecture.md) and what may come after: our own buses, effects on a track, effects in series.

The firmware facts below were read from the findings and the code on 2026-12-21 and are **[D]** unless marked. Nothing was run.

## 1. The idea

Elektron's path is fixed: the order is code and not a table. We describe it and use its openings. What runs in our own code we design as we like.

```text
Elektron's path   voice ─► filter ─► track ─► sends ─► master      described, order fixed
                    ▲        ▲          │        │         ▲
openings         take over take over    tap     join      join
                                        ▼                  │
our part                             [ bus A ] ─► effect ─► effect ─┘   ours: any order, any bus
```

Three things, each with one owner:

| | What it is | Changes | Owner |
| --- | --- | --- | --- |
| **Path** | the device: stages, their buses, the openings | never | device data, `packages/chain` |
| **Routing** | what the user set up: which effect, on which bus, in which order | when the user changes it | the service, saved with the project |
| **Schedule** | the list the DSP runs, one row after the other | worked out from the two | a pure function in `packages/chain` |

## 2. Why it can grow without touching a module

An effect is already called with an input and an output buffer (`DK_FX_IN_IN`, `DK_FX_IN_OUT`, `sdk/dsp/contract/dk_fx.inc`), and the DSP already runs our effect rows in the order of a table. So the DSP needs one new idea only: a row names its buses.

```rust
/// One step of our own part. The DSP runs them in order and decides nothing.
struct Step {
    effect: Row,
    input: BusId,     // Elektron's master, track 5, or a bus of ours
    output: BusId,
    key: Option<BusId>,   // a second input, for a sidechain
}
```

| To get | The schedule holds |
| --- | --- |
| today's master effect | master → master |
| today's send | tracks, by amount → send bus → return |
| two effects in series on a track | track 5 → bus A, bus A → track 5 |
| a group bus | tracks 1 to 4 → bus A, bus A → master |
| a sidechain | track 5 → track 5, key = track 1 |

A new kind of routing is a new list, not a new code path. A module says what it is, never where it runs.

**What is refused, by name:** a step that reads a bus before anything wrote it (so no feedback loops), a bus the device does not have, more steps or buses than there is room for, and an effect whose cost no longer fits.

## 3. The two kinds of opening

- **Take over:** one module stands in for a stock stage, chosen from Elektron's own list: a machine for the voice, a filter for the filter stage. The number in that list, the saved choice and the fallback belong to a service, as for machines today. When nothing is loaded, the stock stage runs.
- **Join:** our steps run at a point between two stock stages. All steps of one point form one list.

Machines and filters share how a take-over works (number, assignment at start and live, record check, what happens when the module is missing). They stay two types, because a filter has two functions for each voice, three knobs on Elektron's page and no page of its own.

## 4. What each device allows

| Wish | Digitakt II | Digitone II | Syntakt, digital tracks only |
| --- | --- | --- | --- |
| replace the voice (machines) | works today | works today | works today |
| replace the filter | proven in #689, needs one flash | the same | not looked at |
| two effects in series on the master or a send | the master runs its rows in order today; on a send to be checked | the same | needs our effects there first |
| an effect on one track | one new opening | harder: 16 voice buses and a map to tracks, no track buses | one new opening, its place is known |
| an effect before the filter | a known place, per voice | the same | a known place |
| a group bus with an effect | one new opening **[inferred]** | one new opening **[inferred]** | one new opening **[inferred]** |
| our own send that returns to the master | works today, 2 slots | works today, 1 slot | needs code in the main processor's mixer |
| a sidechain | one new opening **[inferred]** | one new opening **[inferred]** | one new opening **[inferred]** |
| change the order of Elektron's stages | replaces the function that runs each block: not planned | the same | the same |

- On the Digitakt II, track audio is within reach after Elektron's sends have read it. An effect put there would not be heard in Elektron's own reverb and delay. To be heard there it needs an opening one step earlier.
- The Syntakt's analog tracks, Analog FX block and FX track stay off limits.

**Room:** by the model of finding 06, about 56 to 67% of a block is free on the Digitakt II and 33 to 48% on the Digitone II. It has not been measured on hardware. An effect of ours costs from about 700 instructions, against 667,000 cycles in a block; a send row on all 16 tracks costs about 3,700. Every added effect on every track multiplies, so the schedule adds up the cost before it accepts a step.

## 5. What this asks of the code now

Almost nothing, and that is the point. Three choices keep the way open:

1. **Saved routes are kept by name or a number that is never reused.** `Route` does that. A bus gets the same treatment when it comes.
2. **One place decides.** `fx` already asks `packages/chain`. No service adds a rule of its own about where something may go.
3. **An effect never assumes the master.** The rule goes into the effect contract and its test: the rig runs each effect once on a buffer that is not the master.

## 6. Order

1. **With filters (Phase 5):** the take-over opening, and the voice and filter stages in the device tables. Machines are described the same way.
2. **Before the first feature with a bus:** one probe. An effect on one Digitakt II track, and two in series, as a throw-away build. It answers whether we may write to a track's audio at that point, what it costs on hardware, and whether it sounds right.
3. **With that feature:** `Step` with its buses, the schedule, and one new opening. The routes of today become lists of steps, and the two code paths for master and send become one.
4. **Then** other buses, groups and sidechains, each when wanted.

Steps 2 to 4 are not scheduled. Building them ahead of a feature would add code to the DSP and to the card for nothing.

**Test of the design:** a new bus or opening is a row in the device table and the code of that opening. If a module or another service has to change, the design has failed.

## 7. What it costs

- On the card and in memory: nothing before step 3. Each bus of ours takes 256 bytes of DSP memory, and a step at most two more words in its row.
- A row of effects stays a list. No graph and no nodes: an order that a user can read from top to bottom is enough for everything in section 4.

**Against the decisions of 2026-12-11** (signal chain model, section 7): no graph, no change of the device's path at run time, and machines are not routes all stay. One changes when step 3 is built: "no effect ordering within a route". The order of our own steps is then the user's choice and is saved.

## 8. Open

- What the filter hooks cost the emulator, which stopped #689 (Phase 5 measures it first).
- Whether the filter hooks could be installed from the card, as `services` do on the main processor, in place of a flash. #689 did not try it.
- The real free time of the DSP on both devices, and of the Syntakt's second processor.
- Where the amp sits among the Digitakt II's stages.

## 9. For Em

1. The three layers: path, routing, schedule.
2. Two kinds of opening: take over and join.
3. Changing the order of Elektron's own stages is not a goal.
4. Nothing of buses is built before a feature needs it; the probe comes first.
