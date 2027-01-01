# The device model

Status: design, 2027-01-02. Em said yes to steps 1 and 2 and to this structure, "as long as it's extensible in the future"; they are being built. Facts from a reading of `origin/main`; nothing was run.

## What it is

One description of a device as a musician sees it: its tracks, what a track is made of, where the sound goes, and where digikit may
step in. Every feature asks it. It says what the device **is**. It does not say where that lies in the firmware (`ports/`), nor what
is happening now (the services).

    DEVICE
      tracks 1 to 16 ........ machine > filter > amp, with LFO 1 to 3
      FX track
      sends ................. delay, reverb, chorus  (+ effects of ours)
      master ................ compressor, overdrive  (+ effects of ours)

## Why: the same fact is known in several places

| Fact | Source | Copies |
| --- | --- | --- |
| which tracks are digital | `digital_tracks = 8` in `devices/syntakt.toml` | the rule "the first N are digital" is only implied, in `devgen.rs` |
| the FX track's number | `devices/*.toml` | `FX_TRACK = 16` by hand in `midi-mappings` |
| what a track is called | nowhere | `mapping_text.c`, `mapping-text.ts`, snapshots' `opened_fill.c` |
| which knobs belong to machine, filter, amp, LFO | `[sound_knobs]` has machine, filter and "common" | amp, LFO and sends are a comment |
| which routes an effect can take | `devices/*-chain.toml` | `services/fx/src/placement.rs` builds its own list |

`packages/chain` has buses, stages and sites for the Digitakt II and the Digitone II. Product code uses only its route decision. The
tables that are generated from it (`ports/bindings/chain`) have no reader.

## Rules

1. Nothing goes in without a reader. Each step below names its readers and the lines that go away.
2. Pure data and pure questions: the same code on the device, in the Workbench and in tests. It calls no firmware.
3. A device takes along only what runs on it. The picture and the long names stay on the computer.
4. What may be written stays one decision (`TrackLimits`). The model describes the Syntakt's analog tracks, and says that digikit does
   not write them. It never makes them writable.
5. No device name in code: a device differs by its data.

## Steps

1. **Tracks.** Each track has a kind (digital, analog, FX) and a name, in the device files. `TrackLimits` is generated from the kinds.
   Readers: `TrackLimits`, the names in MIDI MAPPINGS (device and Workbench side) and snapshots. Goes away: three copies of the names,
   the FX number by hand, "the first N are digital".
2. **Parts of a track.** Machine, filter, amp and LFOs become stages, and `[sound_knobs]` names the stage of each knob. Readers:
   `device-knobs` (which knob belongs to what), the new filters (which stock knobs does a filter take over?). Goes away: "common".
3. **The picture in the Workbench.** The signal path of the connected device, what of ours sits where, the knobs of a stage. First
   thing that a user sees of it. Reader of stages, sites and step 2. No firmware change.
4. **Routes from the data.** `fx` takes its routes from the chain data instead of its own list, if it costs no memory worth naming.

Steps 1 and 2 come before the filter service, because the filters need the answer of step 2. Step 3 comes after the first filter.

## What it opens later (ideas, each with its own yes)

Every track, part, route and site has a stable id (`track.amp`, `send.delay`). Whatever else knows an id can be joined to the picture:

- **Cost:** the profiler adds up instructions per stage already (`packages/dkprof/src/stage.rs`, `[[chain.stage.part]]`). The picture shows
  them on the boxes. Emulator: all parts. Device: our own modules, as the DSP link measures them.
- **Who holds a knob:** the hand, a snapshot, MORPH, a MIDI mapping, an LFO.
- **Does it fit:** before a module is installed: is its place free, does its cost fit beside the others, is there memory.
- **After a crash:** the box of the module that ran when the DSP stopped (the reply record names it).
- **Into the firmware:** from a box to its functions, for work on digikit itself.

## What can move out of the services (Em asked, 2027-01-02)

The line: a service keeps what is true **now** and everything that **does** something in the firmware. What is always true of a device, or
follows from facts alone, is a question to the model. Something moves when a second reader needs the same answer, not before: code that a
service uses is copied into its file, so a shared rule costs bytes in each of them.

| Today in | What | Second reader | When |
| --- | --- | --- | --- |
| `device-knobs` `track_knobs.rs` | which knobs a track has with this machine and this filter type | the filters, the Workbench's picture | step 2, and with the filters |
| `fx` `placement.rs` | which routes this device offers an effect (the rule itself is in the model already) | the picture, "does it fit" | step 4 |
| `fx` `page_plan.rs` | where the knobs of an effect appear | the Workbench, the next kind of module with pages | with the filters, if they need it |
| `sequencer` `record.rs`, `track_length.rs` | 128 steps, written twice | none outside yet | when a second reader comes |

Stays in the services: hooks, memory, values, what is loaded, what the user has chosen, every write, and when it happens.

## Left out, until something needs it

The sequencer's numbers, long parameter lists, the stock knobs' names (they stay in the firmware), inserts per track.

## Open

- Bytes of steps 1 and 2 on the device: to be measured before they are built. Expected: no growth of the always loaded part, since
  they replace tables that exist.
- The Digitone II's and the Syntakt's parts of a track need a check against the firmware ([D] today).
