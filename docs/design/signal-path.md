# The signal path: Elektron's, ours, and where they meet

Status: **direction agreed with Em, 2026-12-21. Nothing is built.** Em's order: describe the existing path first, then measure the room on each device, and only then decide on buses and rerouting. It builds on the [signal chain model](../plans/signal-chain-model.md) (`packages/chain`) and serves Phase 5 (filters) of the [extensible architecture plan](../plans/extensible-architecture.md) and what may come after: our own buses, effects on a track, effects in series.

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

### What the stock stages around an opening expect (proposed 2026-12-24, waits for Em)

Em's idea, brought by the session "Review pull request 1357". SHOT plugs into three stock voice paths. At the start of a note each expects something else of the voice, and nothing says so. The faults were found one by one [measured there on the emulator, not checked here]:

- Digitakt II: the pan stage keeps a stereo gate per voice pair. The stock note start clears it for our tracks, and we set it only after our first block, so the left side is silent for 32 frames. A fix is in progress (lane `pair-gate`).
- Digitone II: both sides start together, with a fade-in of about 85 frames, probably the stock amp attack.
- Syntakt: our first 32 frames fall to 0 and then return to full level. A stock machine does not do this. Cause open.

**Proposal.** Each opening in a device's chain file also states what the stock stages around it expect: what they read, when they read it, and what they do to the sound next. Three parts, each in its own place:

| Part | Home |
| --- | --- |
| The fact: "the pan stage reads the stereo gate before the voice runs" | the device's chain file |
| The decision: "this machine is stereo, so the gate is open" | `packages/chain`, pure, host-tested on every device |
| The write | device code of the service or hook that owns the opening |

An expectation with no code that meets it is an error of the build or of a host test, so a new device or a new kind of take-over cannot forget one.

**Tests.** The SHARC rig runs our code without the stock stages, so it cannot see these faults. One small test machine (mono and stereo) per device, with the real DSP code, checks the start of a note: first sound on frame 0, on both outputs, for a first, a repeated, a retriggered and a choked note, and after a machine change. Not every machine: they share the same voice adapter. The Digitone II sound test of the [machines](machines-structure.md) step 5 becomes the first of these.

**Order.** The faults are fixed first, by the sessions that have them; each fix names the expectation it found. The model comes before the filter rebuild (#689), which takes over a stage in the same way. Limit: only expectations with a user are written down, not every property of the stock path.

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

1. **Describe what is there.** The device tables get the stages, buses and openings that exist, with the voice and filter as take-overs. First readers: `fx` (routes, done), the picture of the signal path in the workbench (side track S4), then filters (Phase 5), with machines described the same way. No buses of ours, no steps, no reordering.
2. **Measure the room** (section 7). It needs no new structure and can run beside step 1.
3. **Decide** with the figures: is an effect on a track, a bus or a sidechain worth building on this device, and how many can run at once?
4. **Only if so:** one probe (an effect on one Digitakt II track, then two in series, as a throw-away build), then `Step` with its buses, the schedule and one new opening with the first feature that uses them. The code paths for master and send become one.

**Test of the design:** a new bus or opening is a row in the device table and the code of that opening. If a module or another service has to change, the design has failed.

## 7. How much room there is

**Memory is not what is short on the audio processor; time is.** Free fast memory (L2): 914 KB on the Digitakt II and 466 KB on the Digitone II (finding 100, **[V]**). Time by the model of finding 06: 33 to 44% of a block is used on the Digitakt II and 52 to 67% on the Digitone II, with no module and nothing measured on today's firmware versions. The stock load hardly depends on what plays: 16 notes cost as much as one.

**What we have to measure with:** the debug module counts the cycles of our rows and the largest stock block on a real device (`PROFILE_DSP`); `wb profile calibrate run` plays the same set-up on the device and the emulator and fits a factor between them; `wb profile report --cpu sharc` splits the emulator's count by function; `cf.profile` does it for the ColdFire side and the Syntakt's second processor; `packages/dkprof` has the budget and the verdict.

**What is missing:** a sum per stage of the signal path. The report names functions. With the stages in the device tables it can add up voice, filter, sends and master, on the emulator, and give device figures through the calibration. That is a small addition to `dkprof` and the first use of the stage table that saves work.

**The study,** each step with a figure per device:

1. *Stock load on real hardware,* with no module, quiet and busy, with `calibrate run`. One session of Em with each device. It replaces the model.
2. *The split by stage,* from the emulator with the fitted factor.
3. *Our own share:* the cost of an empty effect row, a send row on 1 and 16 tracks, a machine, and what each would cost once per track.
4. *What could be saved,* in this order: our own code (row dispatch, the send sum); stock work whose result nobody hears, such as a stock voice under one of our machines or a stock filter under one of ours; then stock loops that can be written faster. On the Digitone II an unused voice costs as much as a playing one, about 10,400 instructions each and 16 of them (finding 18), so it is the largest single item: half of all the work. It cannot simply be skipped. Its oscillators run on, and the next voice reads one of its buffers. An exact skip was judged not worth it for the emulator; on the device the gain would be real, so it is looked at again there.
5. *Unloading stock parts.* Removing stock machines or effects from memory gives memory back, which the audio processor does not need today, and no time, because time goes to what runs. Not running them is step 4. On the ColdFire side the Digitakt II is the tight one: about 1.3 MB for everything of ours. There the question is what of the stock firmware can be given up safely, and it is answered from the memory map first: read only, no device.

**Figures so far** (steps 2, 3 and 5, emulator instructions, no device figure): [finding 231](../findings/231-headroom.md); the stage sum it needed by hand is designed in [stage-profile](stage-profile.md).

**Stop rules.** If the real load leaves less than about a fifth of a block for our use on a device, there are no per-track effects there, and effort goes to step 4 first. Nothing of the stock firmware is skipped or replaced before a second look at the bytes, a comparison of the sound on the emulator, and Em's OK. The Syntakt's analog side is not touched.

## 8. What it costs

- On the card and in memory: nothing before step 4. Each bus of ours takes 256 bytes of DSP memory, and a step at most two more words in its row.
- A row of effects stays a list. No graph and no nodes: an order that a user can read from top to bottom is enough for everything in section 4.

**Against the decisions of 2026-12-11** (signal chain model, section 7): no graph, no change of the device's path at run time, and machines are not routes all stay. One changes when step 4 is built: "no effect ordering within a route". The order of our own steps is then the user's choice and is saved.

## 9. Open

- What the filter hooks cost the emulator, which stopped #689 (Phase 5 measures it first).
- Whether the filter hooks could be installed from the card, as `services` do on the main processor, in place of a flash. #689 did not try it.
- The real free time of the DSP on both devices, and of the Syntakt's second processor.
- Where the amp sits among the Digitakt II's stages.

## 10. Agreed (Em, 2026-12-21)

1. The three layers: path, routing, schedule.
2. Two kinds of opening: take over and join.
3. Changing the order of Elektron's own stages is not a goal.
4. Describe the existing path first, then measure, then decide. Nothing of buses is built before that.
