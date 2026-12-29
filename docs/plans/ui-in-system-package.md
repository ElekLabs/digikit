# core/ui in the system package, and smaller device proofs

Date: 2026-12-18. Status: **direction agreed with Em; not started.** It starts after the key and encoder rules ([shortcuts.md](shortcuts.md) section 8). Marks: **[D]** read or measured once,
**[O]** open.

## 1. Goal

- The flashed firmware holds only what must work without the card or must repair it (the rule of [resident-core-and-system-package.md](resident-core-and-system-package.md)).
- A change to our screens needs no reflash.
- A change to one part runs the tests of that part, not about 200 device runs.

**Rule (Em, 2026-12-18):** new UI code goes in the system package by default. It is flashed only if it must work without the card. Exception until step 4: the key and encoder rules, which belong in the
view pool.

## 2. What core/ui is, and where its jobs belong

core/ui implements `<dk/platform/ui.h>`: it builds menus, dialogs, module pages and text input from the firmware's own screen objects. It is a flashed module of its own, not part of the runtime. It mixes
three jobs:

| Job | Contents | Belongs |
| --- | --- | --- |
| Hooks | the SETTINGS list tail, the SETTINGS destructor, the machine view capture | flashed, as stubs over a table row; an empty row keeps the stock behaviour |
| Firmware adapter | views, menus, dialogs, canvas, text input: every `dk_fw_*` call and every object the firmware points to | system package |
| Rules | the view pool, dialog queue, window pool, menu owners, timers, key-release queue | crates or pure C without firmware, tested on the host, linked into the adapter |

It is no card service: the DIGIKIT menu needs it in safe mode, where no service is loaded.

## 3. What is there and what is missing [D]

- With no package nothing calls `dk_ui_*`; only the three hooks run. About 20 KB of text and rodata could move; the stubs stay below 1 KB. Stored: 13,040 bytes on DN2; on the Syntakt at most the
  unpacked size, because each byte there costs a stored byte ([finding 159](../findings/159-syntakt-inplace-unpack-bound.md)).
- **Present:** the package hook for the SETTINGS rows (`PackageHooks::ui`), refusal stubs for absent `dk_ui_*`, and the declaration of every `dk_ui_*` import in `sdk/decl/imports/ui.toml`.
- **Missing:** firmware addresses for package code (`dk_fw_*` is resolved when the firmware is patched, and card services use the port file); package hooks for the poll, the key route and the unload
  observer; a module's `dk_ui_*` import that resolves to the package.
- **Constraint:** the firmware keeps pointers to our views, vtable copies and callbacks. The package is never unloaded or replaced while it runs, which is its rule already.
- The design system draws nothing before the package is loaded and has no objection (2026-12-18).

## 4. Steps

Each step is a PR of its own and leaves the device as it was.

| Step | What | Proof |
| --- | --- | --- |
| 1 | Separate rules from adapter in place, one owner at a time, as the view pool did. No behaviour change | the host tests, unchanged, before and after; the UI device tests |
| 2 | Contract tests for `dk_ui_*`: one suite over the declared imports that runs against the host fake and against the real adapter | the suite, with a device run of it per device |
| 3 | Firmware addresses for package code, and the missing hooks, with core/ui still flashed | host and assembly tests of the resident table and the hooks |
| 4 | Link the adapter into the package and leave the stubs | the contract suite, and one targeted device set: cold boot, core-only, safe mode, menus, pages, text input, module reload |

Step 4 changes boot and loading, so host tests alone cannot prove it.

## 5. Smaller device proofs

Today `tools/nx/runtime-areas.json` maps source files to device tests by hand, five entries for core/ui alone. Two changes, both in line with [one-to-one-declarations.md](one-to-one-declarations.md):

1. **Selection by structure.** Each part is a folder and an Nx project with its tests beside it, and its dependencies are the real ones (Cargo, `module.toml`). `nx affected` then selects its tests, and the
   entries of that part in `runtime-areas.json` are deleted in the same PR. No new rule is added to the selection code.
2. **The contract boundary** (step 8b there; Em, 2026-12-12). A runtime change that leaves the service and module ABI alone runs the contract suites and the basic device check. Part of it exists: an area's
   `dependents` run only when the ABI class is breaking or unreadable. **[O]** The list of runtime contract tests that are still missing at host and assembly level; nobody has made it. Make it before step 2.

**First, as a PR of its own (Em, 2026-12-18): a version bump must not select everything.** Measured in the gate of feat/shortcuts-view-scope: the version line in `runtime/core/module.toml` selects all 81
device test files, the next widest changed file 28. The cause: that file is in the area `image`, whose tests are `@all`, as it also describes how the image is built **[D]**. The version has a second, official
place, `[runtime] version` of `sdk/decl/version.toml`. So the version leaves `module.toml`, its readers take the official one, and the area stays as it is. Needed with it: an assembly test that loads a content
module, a service and the system package under the current version and refuses each under another one; today only services have it **[O]**.

## 6. Flash space on the Syntakt: the copied tables

`patchkit size` (2026-12-18): core/rows takes 39,040 stored bytes on the Syntakt and 0 on DN2. About 37 KB of it are copies of the firmware's own parameter and machine tables with room for our rows, by
arithmetic from the strides and row counts in `runtime/platform/rows/module.toml`; code is below 1 KB **[D]**.

**Idea [O]:** store only our rows and build the larger tables at reset, from the originals in the stock image. It needs no card. To prove first: that the reset-path loader of core/expansion can copy from
the image before the stock boot reads the tables, and that no original has been changed or overwritten by then. It runs on every boot, so it needs emulator runs of every boot level and a session on a real
Syntakt. Do it when the Syntakt gets tight (about 35 KB free today), before step 4 of this plan if space is the only reason.

**Parked (Em, 2026-12-21) [D]:** until a Syntakt feature runs short of flash. Investigation result:

- Build at reset saves about 32.8 KB stored: the parameter table (26,260 B), the pagemap (5,940 B), and the names, permit and pertype tables.
- RAM and boot cost stay unchanged: the reset loader of core/expansion already copies the stored copy to RAM.
- It needs a "copy from anchor" loader section type in patchkit and in core/expansion. The anchors are hash-guarded.
- Rejected: reference in place (no room to grow the tables) and compression (it adds a decompressor and keeps the dependence on the firmware bytes).
- Proof when taken up: a ColdFire-rig loader test that compares the RAM bytes with today's copy, then one Syntakt boot.

## 7. Other candidates

Dropping any other module saves less than 1 KB on DN2. What remains is the resident part of the runtime: 142 KB of text and data now, against about 108 KB estimated in November. **[O]** Whether both numbers
count the same things, and what grew; check with `patchkit size` groups before planning anything.
