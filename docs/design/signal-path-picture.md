# The signal path in the Workbench

Status: built, 2027-01-02. Em chose look A (boxes and lines), then version B of the layout: elkjs places the boxes and the lines,
one flow from top to bottom, at full size. Step 3 of [the device model](device-model.md).

## What a user sees

Explore gets a third view: List | Map | **Path**. At the left the tracks and, under them, the audio inputs; in the middle the way of
the selected one's sound to the outputs, one number on each box. It scrolls; it is never shrunk. A click selects a box: its lines and the boxes at their
other ends light, the rest is dimmed, nothing moves, and its page opens at the right with "From" and "To" in words.

The main way of the sound stands at the left and is the brightest line; sends and returns are fainter. Boxes that share their
lines stand in a frame with one line in and one out. A line that goes back (an analog FX block into the sends) is drawn upward,
and the page of the box that it leaves says "Back to Sends".

A selected step belongs to one picture (release and source) and ends with it, also when the view changes.

A picture shows what the sound of its source passes: every node that its lines lead to (`Topology::path` for a kind of track,
`path_from` for an input). A box that another source feeds too says so on its page ("Also from: Inputs L/R").

## Who does what

| Layer | Job |
| --- | --- |
| `packages/device-model` | the topology: nodes with stable ids, edges, the path of a track |
| `packages/workbench-core/src/path` | the graph of a picture, the size of each box, the layout, what a selection lights, costs by box id, the track names, the words above the picture and on a step's page |
| `apps/desktop/ui/src/explore/path` | a thin view: buttons, frames and SVG lines at their places; it draws and reports clicks |

Frames, the main way and the sizes come from the topology's data. Nothing is decided by a device's name or a list of node ids.

Each step and each frame has a line icon beside its name. The chain file says what a step does (`kind` of a
`[[topology.node]]`, a closed set in `packages/device-model`); `apps/desktop/ui/src/path-icons.ts` has a drawing for each kind,
and does not compile when one is missing. A box shows the number that a capture has for it alone, with "+ shared" when it also has a part of a count with other steps,
or "Shared" when it has only that; its page names them. One line above the picture says what the numbers are, from when, and how much of the load is in no step.

## Where the layout runs

The topology is fixed data, so the layout runs when it changes, not in the app: `node packages/workbench-core/scripts/path-layout.ts`
writes `src/path/gen/places.json`, and `@digi/workbench-core:check-generated` (part of `mise run lint`) fails when that file is
stale. elkjs is a development dependency; the app gets only the places. `layOut` (`layout.ts`) is the one function that
places a graph, so it can move to run time if a picture ever depends on the target.

elk spreads the ends of a box's lines along its side, which bends the main way. So `layOut` runs elk twice: the second run has
fixed ends, the main line in the middle of the box and the others beside it in the order of the first run (`spine.ts`).

No picture is wider than 580 px, what stands beside the list in a window of 1200 px (`path-picture.test.ts`). In a narrower window
it scrolls sideways, with a shade at the edge beyond which it goes on.

## Rules

1. One target: the numbers are those of the target that is selected in the Workbench. No switch "cost from", no switch for the device.
2. "Not measured", never 0. Opening the picture measures nothing.
3. Ours and the firmware's are told apart by shape and word, not by colour alone. Nothing is decided by a device's name.
4. Dashed: not checked yet. The Syntakt's analog tracks and its analog FX block are shown; the page of each says "Analog circuit. No digikit modules here."
5. Without a target the picture stands all the same: the stock path, no machine names, no numbers.
6. A box links only to pages that exist: its functions, its knobs. Facts of a module stand there without a link.

## Which release

Each chain file says on which OS release its topology was read (`read_on`). A page of a box names it; the picture of another
release of the device says "Checked on OS 1.17." above it. Modules and captures of the target show only on the release that the
target runs (`data/firmware-hash.ts`).

## Where the numbers come from

No live source measures the sound chip today: "Running now" has the main processor only. So the first version shows the last capture of
this target and says so above the picture ("From capture, 14:32"). A live source for the sound chip is a step of its own, behind the same
`LiveSource`. Only the emulator counts these blocks, so for a device the line says "Load: only in the emulator for now."

## Later, each with its own yes

Look C (the cost as width) for profiling; who holds a knob; does it fit; the module that crashed; modulation as a second kind of line.
