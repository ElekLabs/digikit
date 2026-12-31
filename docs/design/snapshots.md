# Snapshots

A snapshot keeps the knobs the user chose; 16 a project. Screens: [snapshots.c](../../sdk/stories/scenarios/snapshots.c),
`sh sdk/stories/scenarios/snapshots-look/run.sh`. **[D]** measured once, **[I]** inferred, **[O]** open.

EDIT, turn knobs, YES: the changed knobs are kept and go back. YES + TRIG 1-16 sets one, again puts it off (free in stock [D]). MORPH
moves between A and B. Look A (grid) is recommended over list B: 16 states at once, not 3.

## Owners and files

- `services/snapshots`, owner `Snapshots`: `slots`, `WayBack` (what is on and how to put it back), `Edit`, `Morph` (pure values); firmware knobs
  behind a faked trait. UI task only.
- `modules/tool/digikit/snapshots`: pages, menu, header, key binding.
- `dk/platform/snapshots.h`: a write names the revision seen. Stock knob naming moves from `services/midi` to a shared crate.

## State

|State|Writer|Changed since looked|Start, end|
|---|---|---|---|
| slots | UI task | revision refuses | EDIT, PASTE; CLEAR, REMOVE |
| way back | UI task | each knob compared with what we wrote | on; off |
| edit (RAM) | UI task | kit checked each pass | EDIT; YES, NO, load, unload |
| A, B, MORPH | UI task | empty A or B stops MORPH | SET A, turn; YES |
| cursor, COPY (module) | UI task | reads again | page open, close |

Knobs are written by the stock setter, flags `(0, 0, 1)`: no step lock, no MIDI out [D, 238].

## a) Saving while a snapshot is on

The firmware saves what is in the kit, also into its autosave ([236](../findings/236-fx-values-outside-stock-files.md) [D]). The Rytm stores scenes as
locks apart from the kit values ([manual](https://elektron.se/wp-content/uploads/2024/09/AnalogRytmMKIIUserManual_ENG_OS1.70_231122.pdf) 10.3), the
Octatrack likewise in the part; so a save there keeps your own values [I].

- A layer the kit does not see needs a hook in the audio path: no.
- Putting back before the save misses autosave, SAVE KIT and pattern copy, and is heard: no.
- **Recommended: the kit saves what you hear, and the project saves the way back with it** (a project setting in the `.dkp`, no new hook). After a
  load the snapshot shows as on and the same key puts it off.

Cost: power-off without a project save keeps the values but loses the way back. A copied pattern or saved kit holds the values.

## b) A turned knob

**The hand wins.** Off restores only knobs that still hold the value we wrote; one that the user or a MIDI mapping moved stays. Also covers kit
load, pattern reload and a new machine. Another snapshot replaces the first in one pass: off, then on.

## c) Changes while on

- Pattern or kit: the way back names its kit; the snapshot stays on there. One way back: a snapshot set in a second pattern leaves the first with
  its values.
- Other machine, module not loaded: the knob is skipped and kept.
- A queued pattern cannot split one pass [D, DT2 probe].

## d) Locks, LFO, recording

A lock plays on its step; the LFO moves around the new value. We record nothing. EDIT is refused in live recording (needs the recording byte of
finding 147 [O]). A turn with TRIG held stays a stock lock.

## e) EDIT

It copies all track values at the start (about 3 KB of RAM) and compares each pass. Another pattern: EDIT waits (`GO TO A01`). A MIDI mapping counts
as a hand. Other pages do not end it; YES or NO does. Its changes are also the way back, so a project save during EDIT loses nothing.

## f) MORPH

A knob in only A or B moves between that value and yours. Written once per UI pass (about 17 ms), only when MORPH moved, only values that changed. Two snapshots of 40 knobs: 80 calls, about 5 ms [D, emulator].
Steps are those of a knob turn over 0 to 127; a fast turn jumps [I]. Choices switch at 64. Syntakt steps
were late at 392 calls, not at 49; 80 is not measured [O]. A turned knob leaves MORPH until off.

## Saved form

Project settings, never the card record. Big-endian.

|Key|Bytes|
|---|---|
| `s1`..`s16` | header 4: version, count, 2 spare. Stock knob 6: kind, track, owner, mirror, value (2). Module knob 12: kind, track, TargetId (8), value (2) |
| `ab` | 4: version, A, B, MORPH |
| `back` | header 6: version, reason, slot, MORPH, kit, count. Knobs as above plus the written value (2): 8 or 14 |

Limit 48 knobs a snapshot. With the largest effect data a DT2 project has 4,711 B for all settings [D]. The largest way back of stock knobs is 774 B,
which leaves **16 snapshots of 40 stock knobs** or 20 module knobs (less with other settings). Over 1,024 B a way back takes two values. Saving a
snapshot reserves room for the way back, so setting one never fails. Key overhead [O].

## Order of work (each usable alone)

1. Slots, EDIT, on and off, way back, grid page: DT2, DN2, Syntakt 1-8.
2. Opened snapshot, REMOVE, COPY, PASTE, CLEAR.
3. MORPH.
4. FX page knobs, MIDI actions. Syntakt 9-12 only once the firmware's setter is proven and agreed. Never its FX track, FPGA or timers.

Measure first [O]: reading 1,536 knobs, room on DN2 and Syntakt, YES + TRIG on a device.
