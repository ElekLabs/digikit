# The signal path in the Workbench

Status: design, 2027-01-02. Em chose look A (boxes and lines) on a study page; checked against the components by the owner of the design
system. The graph is being built in `packages/device-model`; the view is not started. Step 3 of [the device model](device-model.md).

## What a user sees

Explore gets a third view: List | Map | **Path**. At the left the tracks, in the middle the selected track in full (machine, filter, amp)
with its way through the sends to the master, one number on each box. A click selects a box; its page is at the right, as in the list.

First version: path, boxes, one number each, a click. No zoom, no animation, no modulation.

## Who does what

| Layer | Job |
| --- | --- |
| `packages/device-model` | the graph: boxes with stable ids, lines, the path of a track, checked or not |
| `packages/workbench-core` | two pure files: places for boxes and lines; costs joined to boxes by id |
| `apps/desktop/ui/src/explore` | one thin view: SolidJS elements, SVG lines; it draws and reports clicks |

- **New:** the track list (a plain listbox of 16 rows and FX), `PathBox`, `PathLines`, a small `StagePage` inside `DetailPage`.
- **Used again:** the `Segmented` switch (its mode moves from `map/` to `exploration.ts`), `UsageBar` (its field `bytes` becomes `size`,
  and a hatched class for ours), the look of `ParameterPath` (`explore-step`), `RunningSwitches`, `neighbour` of `map/map-cursor.ts`
  (lifted out of `map/`).
- **Selection:** `ExploreItem` gets `{ kind: 'stage', id }`: one selected thing for all views. Tab: one stop for the list, one for the
  picture; arrows move, Enter opens, Escape goes back.

## Rules

1. One target: the numbers are those of the target that is selected in the Workbench. No switch "cost from", no switch for the device.
2. "Not measured", never 0. Opening the picture measures nothing.
3. Ours and the firmware's are told apart by shape and word, not by colour alone. Nothing is decided by a device's name.
4. Dashed: not checked yet. The Syntakt's analog tracks and its analog FX block are shown; the page of each says "Analog circuit. No digikit modules here."
5. Without a target the picture stands all the same: the stock path, no machine names, no numbers.
6. A box links only to pages that exist: its functions, its knobs. Facts of a module stand there without a link.

## Where the numbers come from

No live source measures the sound chip today: "Running now" has the main processor only. So the first version shows the last capture of
this target and says so beside the bar ("From capture, 14:32"). A live source for the sound chip is a step of its own, behind the same
`LiveSource`.

## No drawing library for now (looked at 2027-01-02)

About a dozen boxes in a known order: SolidJS elements and SVG lines. `@dschz/solid-flow` 1.0.4 (xyflow for SolidJS) needs SolidJS 2; the
Workbench is on 1.9.15, and its 0.2.6 for 1.x gets fixes only. A React island with the official xyflow brings a second UI framework,
a last resort. `elkjs` calculates places for graphs of unknown shape; ours is known. A library is worth it when people drag and connect
boxes, zoom and move, or when there are hundreds of them: then Solid Flow, after a move to SolidJS 2. Only the thin view would change:
the graph is in the model and the places are calculated apart.

## Later, each with its own yes

Look C (the cost as width) for profiling; who holds a knob; does it fit; the module that crashed; modulation as a second kind of line.
