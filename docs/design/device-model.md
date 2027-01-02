# The device model

Status: Em agreed to steps 1 and 2 (2027-01-02); they and step 3a are built in `packages/device-model`. Steps 3b and 4 are open.

## What it is

One description of a device as a musician sees it: its tracks, what a track is made of, where the sound goes, and where digikit may
step in. A feature that needs one of these facts asks it (the readers of each step are below). It says what the device **is**. It does not say where that lies in the firmware (`ports/`), nor what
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

The chain part (`packages/device-model`, `chain`) has buses, stages and sites for the Digitakt II and the Digitone II. Product code uses only its route decision. The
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
   written; the FX track says `writes`. `TrackLimits` and the track counts are generated from them. `patchkit gen` refuses digital tracks
   that are not first and, on a device with a peer DSP, more than eight digital tracks or a written FX track, so that one changed line
   cannot make the analog hardware writable.

   The FX track comes after the tracks with a sound, so its number is their count: 16 on the Digitakt II and the Digitone II, 12 on the
   Syntakt. Code asks for it and does not hold it: `dk_track_name` calls `dk_device_track_count()`, and the MIDI MAPPINGS page gets
   `fx_track` in its replies. The words ("Track", "FX") are the same in all device files, because one module is built for all devices.
   `sdk/gen/track-names.json` lists the names of each device and tests the C and the TypeScript forms. MIDI MAPPINGS, snapshots and
   mantra's page use them. TRACK MANAGER writes its own form with two digits ("TRACK 03"), so that the track names after the number start
   in one column.
2. **Parts of a track.** Done. `[[part]]` lists each part with a stable id (`track.amp`), its kinds of track, the owners of its knobs and
   whether a sound holds their values ([finding 259](../findings/259-parts-of-a-track.md)). A range of owners holds one or more numbers
   from 0 to 255, and an owner is in one part. The knob facts of `device-knobs` are generated from the parts of a digital track. The new
   filters are the next reader. The parts of the analog tracks are description (rule 4). A part is not a stage of the chain: a later cost
   or holder joins them by id.
3. **The picture in the Workbench.** The signal path of the connected device, what of ours sits where, the knobs of a stage. First
   thing that a user sees of it. Reader of stages, sites and step 2. No firmware change.
   - **3a. The topology.** Done. What is connected with what. `[[topology.node]]` of each chain file lists the boxes: the parts of a track, the stages all
     tracks share and the places where a module can sit; `from` lists the audio that flows into one. Each node has its evidence;
     `proof` says what a node or line rests on: the firmware (the default), the device's manual, or neither, which the picture draws
     dashed. What was not read from the firmware says what would settle it there (`open`). The manual says what is meant, the firmware
     what happens: where they differ, the firmware wins and a finding says so ([finding 266](../findings/266-manual-and-firmware-paths.md)).
     `fn` names the anchor of the function that does a step, which the loader refuses if no port of the device has it.
     `or_after` on a node says that its routing knob can move it there. `feedback` on a line says that it leads back to a node that the
     sound already passed; the order of the nodes and the path of a track skip it. `topology::Topology` answers
     what flows into a node, what comes next, the path of a kind of track and what all tracks share, and refuses a loop without a marked feedback, a line from
     nothing and a track with no way out. `patchkit gen` writes the topologies to `packages/devices/src/gen/topology.json`: the
     Workbench only draws. It holds no position; the view lays the boxes out from their order and lines. The cost groups of the stage profile
     name their nodes ([stage profile](stage-profile.md)). The order of a voice's chain is
     [finding 264](../findings/264-voice-chain-order.md), that of the send effects [finding 265](../findings/265-send-effects-order.md).
     The loader also refuses a line from a later stage of the chain back to an earlier one, a kind of track with a sound and no node,
     and a module place that states a stage of its own (it takes the stage of its site) or lies on the analog side.
     Not built: modulation as a second kind of line. It would be a kind on an edge, which the questions about the path, loops and inputs
     skip. No answer that the topology gives today would change.
   - **3b. The view.** Open. What sits in a module's place comes from the target, not from the model.
4. **Routes from the data.** `fx` takes its routes from the chain data instead of its own list, if it costs no memory worth naming.

Steps 1 and 2 come before the filter service, because the filters need the answer of step 2. Step 3 comes after the first filter.

## How to add

Edit the files by hand, then run `mise run gen:modules`, which writes the generated files (`ports/bindings/`, `runtime/core/abi/src/`,
`sdk/include/dk/shared/tracks.h`, `sdk/gen/track-names.json`, `packages/module-ui/src/gen/tracks.ts`). Commit them.

| To add | Edit by hand | The check |
| --- | --- | --- |
| A part of a track | `[[part]]` in each `devices/<device>.toml` that has it; a row in [finding 259](../findings/259-parts-of-a-track.md) with the owners read from each image | the loader refuses an unknown key or word, an owner in two parts and a range that does not fit |
| A node or a line of the topology | `[[topology.node]]` in `devices/<device>-chain.toml`, with its evidence | the loader names the node or line it refuses |
| A fact of a track or a part | the field in `packages/device-model/src/track/` (`track_group.rs` or `part.rs`, and `load.rs`), the device files, and its reader (for generated code `packages/patchkit-gen/src/track_facts.rs` or `devgen.rs`) | a unit test beside the type; a fact that nothing reads does not go in (rule 1) |
| A device | `devices/<device>.toml` with `[[track]]` and `[[part]]`, beside what [device data](device-data.md) asks for | the tests that walk all device files: no analog track is written |

A new kind of track or a new way to pick an owner also needs its variant in `kind.rs` or `owner_range.rs`, which the compiler then asks
each `match` to handle.

## Left out, until something needs it

The sequencer's numbers, long parameter lists, the stock knobs' names (they stay in the firmware), inserts per track.

## Open

- Topology: what rests on a manual only is listed in [finding 266](../findings/266-manual-and-firmware-paths.md); each has its
  `open`.
- The Syntakt's analog tracks: whether they have the machine, portamento and LFO owners was not read.
- The owners of finding 259 are read once; a second check against the images is open before [V].
