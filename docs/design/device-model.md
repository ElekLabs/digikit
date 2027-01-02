# The device model

Status: Em agreed to steps 1 and 2 (2027-01-02); both are built in `packages/device-model`. Steps 3 and 4 are open.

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

1. **Tracks.** Done. Each track has a kind (digital, analog, FX) and a name in the device files (`[[track]]`). Analog tracks are never
   written; the FX track says `writes`. `TrackLimits` is generated from them, and refuses digital tracks that are not first. On a device with a
   peer DSP it also refuses more than eight digital tracks and a written FX track, so that one changed line cannot make the analog hardware
   writable. The model gives a track its name; MIDI MAPPINGS, snapshots and mantra's page use it. The C and TypeScript name functions take
   only the track number, so all devices must agree on a number's name; `sdk/gen/track-names.json` lists the names and tests both forms.
   TRACK MANAGER writes its own form with two digits ("TRACK 03").
2. **Parts of a track.** Done. `[[part]]` lists each part with a stable id (`track.amp`), its kinds of track, the owners of its knobs and whether a sound holds their values
   ([finding 259](../findings/259-parts-of-a-track.md)). `device-knobs` is generated from the parts of a digital track. The new filters
   are the next reader. A part is not a stage of the chain: a later cost or holder joins them by id.
3. **The picture in the Workbench.** The signal path of the connected device, what of ours sits where, the knobs of a stage. First
   thing that a user sees of it. Reader of stages, sites and step 2. No firmware change.
4. **Routes from the data.** `fx` takes its routes from the chain data instead of its own list, if it costs no memory worth naming.

Steps 1 and 2 come before the filter service, because the filters need the answer of step 2. Step 3 comes after the first filter.

## Left out, until something needs it

The sequencer's numbers, long parameter lists, the stock knobs' names (they stay in the firmware), inserts per track.

## Open

- The Syntakt's analog tracks: whether they have the machine, portamento and LFO owners was not read.
- The owners of finding 259 are read once; a second check against the images is open before [V].
