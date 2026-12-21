# Finish half-done project work at the start

Status: **the rule is agreed with Em, 2026-12-21. Nothing is built: the checks in section 4 come first, and their results go to Em.** PR 3i of the [extensible architecture plan](../plans/extensible-architecture.md). The faults are in finding 228 (lane `arch-project`). The firmware facts below were read once in the code of DT2 1.17 and DN2 1.12 **[D]**; nothing was run.

## 1. What goes wrong

When a project is cleared, renamed, pasted or saved, Elektron does its part first and digikit follows a moment later. What digikit still has to do is only in memory. If the power goes in between, it is lost, and a start looks at the current project alone. The other slots stay as they are.

| Cut after | What the user finds |
| --- | --- |
| clear | the old digikit data loads into the cleared project, because Elektron keeps the old stamp |
| rename | our file has the old name |
| paste | the copy has no digikit data |
| save into a used slot | the changes since the last save are gone, as with any cut save |

## 2. The rule

**Make our files match Elektron's list.** At the start, digikit compares each slot with its file and does what is missing. Doing it twice changes nothing. Nothing is ever deleted: a file that no longer belongs to a slot goes to the archive.

| Elektron's list says | Our file | What we do |
| --- | --- | --- |
| slot is empty | there is one | archive it |
| "NEW PROJECT", same stamp | has another name | the project was cleared: archive it |
| another name, same stamp | has the old name | the project was renamed: rename our file |
| same name and stamp as another slot's file | none | the project was pasted: copy that file |
| another stamp | there is one | leave it, as today: we cannot know |

## 3. How it fits

`ProjectWork` already looks at a slot, plans what is missing and does it. The start check adds a kind of work, `Check(slot)`, with a pure planner that takes the list entry and the files of a slot and returns the same tasks as today.

```rust
fn plan_check(slot: u32, record: Option<SlotRecord>, files: &[SlotFile], twins: &[SlotFile]) -> Vec<Task>
```

- It runs after the current project has loaded, one slot at a time, and only when nothing else is to do. A user never waits for it.
- Only slots with a file, or whose name and stamp match another slot's file, need a look.
- It logs what it did for each slot, and shows one message if it archived anything.

## 4. What has to be checked first

One emulator run each, before anything is built:

1. A clear keeps the stamp in the list and on the card.
2. A rename keeps the stamp, and a load from the card gives the open project a new one. Finding 110 says that a rename makes a new stamp; the code says otherwise.
3. How a cleared slot differs from a project the user really named "NEW PROJECT". If it does not, the second row needs a question to the user in place of the archive.
4. Elektron's list is complete before our services start.

## 5. Stamps can repeat

The stamp is a 30-bit number from a simple generator that never gets a seed. If it starts at the same value at every power-up, two projects made on different days can get the same stamp. Saving one project into several slots also gives them all the same stamp. We use the stamp to decide whether a file belongs to a project, so a repeat could pair a project with another one's data. The check in 4 includes how the generator starts. Name and stamp together are safer than the stamp alone; whether that is enough is decided after the check.

## 6. Tests

- The planner: one unit test for each row of the table, and for an empty card, a full card and a file that cannot be read.
- The power-cut tests of finding 228 with their expected result turned round: after a cut at any step and a new start, the files are as they would have been.
- The start check run twice does nothing the second time.
- One device test: clear a project, cut the power, start again.

## 7. For Em

1. The rule and the table in section 2.
2. Copying a missing file for a pasted project. It is right after a cut paste. It would also give digikit data back to a copy that was made while digikit was not running, which seems wanted.
