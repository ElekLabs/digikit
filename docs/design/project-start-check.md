# Finish half-done project work at the start

Status: **parked (Em, 2026-12-21) until the restructured `fx`, `lfo` and `project` are merged.** The faults are rare: they need a power cut at the wrong moment, or projects changed while digikit was not running, and none has been reported from a device. Then we choose between two ways:

- the rule of section 2 (slot, name and stamp together), or
- an ID of ours in the bytes of a project file that Elektron does not use. Tested on the emulator ([finding 230](../findings/230-project-own-bytes.md)): it survives restart, load, save and rename, and paste copies it. But stock keeps two slot images in memory and reuses them without clearing, so a clear, a save as or a new project can take over the ID of another project, depending on what is in that cache. With digikit running this is solved by writing the ID, or zeros, at every save. After changes without digikit it is one more hint and no proof, so name and stamp are still compared. It writes into Elektron's project file and needs Em's OK.

The same cache decides which stamp a cleared slot ends up with: not always that of the blank project, as finding 229 first said.

The facts are in findings 228 and [229](../findings/229-project-slot-records.md). PR 3i of the [extensible architecture plan](../plans/extensible-architecture.md).

## 1. What goes wrong

When a project is cleared, renamed, pasted or saved, Elektron does its part first and digikit follows a moment later. What digikit still has to do is only in memory. If the power goes in between, it is lost, and a start looks at the current project alone. The other slots stay as they are.

| Cut after | What the user finds |
| --- | --- |
| clear | the old data stays beside the cleared project. It loads into it only when both have the same stamp, which happens (below) |
| rename | our file has the old name |
| paste | the copy has no digikit data |
| save into a used slot | the changes since the last save are gone, as with any cut save |

**Elektron's stamp is no proof of identity.** It comes from a generator that starts from the same value: the first new project after each start had the same stamp, on both devices, and so has every cleared slot. "Save as" and paste repeat it too. Today digikit pairs a file with a project by slot and stamp alone.

## 2. The rule

**A file belongs to a project when slot, name and stamp all match.** At the start, digikit compares each slot with its file and finishes what is missing. Doing it twice changes nothing. Nothing is ever deleted, and where we cannot be sure, a copy goes to the archive first.

| Elektron's list says | Our file | What we do |
| --- | --- | --- |
| slot is empty | there is one | archive it |
| same name and stamp | there is one | nothing: it is ours |
| "NEW PROJECT" | has another name | cleared: archive it |
| another name, same stamp | there is one | renamed, or replaced while digikit was not running. Copy it to the archive, then keep it under the new name |
| same name, another stamp | there is one | loaded and saved without digikit, or replaced. As today: not loaded, and archived at the next save |
| both differ | there is one | another project: archive it |
| name and stamp match the file of exactly one other slot, and the name is not "NEW PROJECT" | none | pasted: copy that file |

A project that the user really named "NEW PROJECT" cannot be told from a cleared one. If it was renamed to that by hand, its data goes to the archive and can be fetched back.

## 3. How it fits

`ProjectWork` already looks at a slot, plans what is missing and does it. The start check adds a kind of work, `Check(slot)`, with a pure planner that takes the list entry and the files of a slot and returns the same tasks as today.

```rust
fn plan_check(slot: u32, record: Option<SlotRecord>, files: &[SlotFile], twins: &[SlotFile]) -> Vec<Task>
```

- It runs after the current project has loaded, one slot at a time, and only when nothing else is to do. A user never waits for it.
- Only slots with a file, or whose name and stamp match another slot's file, need a look.
- It logs what it did for each slot, and shows one message if it archived anything.

## 4. What is still open

1. On a real device: the stamp of the first new project after two power-ups. One minute with the debug module, together with the next hardware session. The rule holds either way.
2. Whether Elektron's list is complete before our services start. Looked at with the first test of the build.
3. Clearing several projects at once: the hook is tested on the host; the stamps were not read.

## 5. The pairing at load, too

The three places in `project_work/plan.rs` that compare stamps ask one function, `belongs(record, file)`, with the name and the stamp. A project that was renamed without digikit then no longer finds its data by the stamp alone, which the fourth row above repairs at the start.

## 6. Tests

- The planner: one unit test for each row of the table, and for an empty card, a full card and a file that cannot be read.
- The power-cut tests of finding 228 with their expected result turned round: after a cut at any step and a new start, the files are as they would have been.
- The start check run twice does nothing the second time.
- One device test: clear a project, cut the power, start again.

## 7. For Em

1. Name and stamp together decide what belongs to a project.
2. Where it could be a rename or another project, we keep the data and put a copy in the archive.
