# The structure of the project service

Status: **agreed with Em, 2026-12-21; being built.** PR 3g of the [extensible architecture plan](../plans/extensible-architecture.md). Read in the code at the head of PR #1353; nothing was run. What the service does is in [digikit project](digikit-project.md).

## 1. What is wrong today, and what is not

This service is in better shape than the plan assumed. Its parts have clear owners, private state and good tests, and everything that reaches the outside goes through two traits with fakes. It holds users' data. So this design changes less than the others.

What gets in the way:

- **Two roots.** `Project<H>` forwards 12 calls to `ProjectService`, adding only the host. A reader has to open both to follow any call.
- **"Engine" says nothing.** It is a folder with everything in it, and its `mod.rs` exports about 100 names, all public.
- **The Project Manager's list lives inside the save and load machinery.** `browse/` is about 1,000 lines of methods on `ProjectService` that read its private fields.
- **Small loops** between the environment, the module restore and the current project, because types sit with the wrong owner.
- Functions with up to 8 arguments, the number 128 written out in 9 places, and a README that names files that do not exist.

## 2. The owners

```text
                 ProjectService<H>  (one UI pass, start, stop, reload)
   ┌──────────────────┬──────┴───────────┬──────────────────┐
CurrentProject    ProjectWork       ModuleRestore     ProjectBrowser
```

| Owner | Today | Owns | Verbs |
| --- | --- | --- | --- |
| `ProjectService<H>` | `Project<H>` and `ProjectService` | the parts and the host | `pass`, `start`, `stop`, `export`, `import` |
| `CurrentProject` | `BoundProject` | the open project: its data, its file, what is unsaved | `load`, `leave`, `freeze`, `mark_written`, `get`, `put`, `remove` |
| `ProjectWork` | the rest of the engine | what is to be done on the card: queue, listing, plan, tasks, retries | `add`, `step` |
| `ModuleRestore` | the same | loading a project's modules after a switch | `step` |
| `ProjectBrowser` | `browse/`, `DataIndex`, `PeekCache` | what the Project Manager shows | `list`, `summary`, `modules`, `settings`, `read` |

**The work no longer reaches into the browser.** Today the save machinery updates the list of projects itself. After, a step says what happened and the root passes it on:

```rust
fn pass(&mut self) {
    let asked = self.host.hook_record().take(&mut self.host);
    self.work.add(&asked, &mut self.current, &self.host);
    self.restore.step(&mut self.host, &self.current);
    if let Some(changed) = self.work.step(&mut self.host, &mut self.current) {
        self.browser.file_changed(changed.slot, changed.has_file);
    }
    self.host.publish(self.status());
}
```

**Safe to repeat** (Em, 2026-12-21). Each piece of work means "make the card match this". `ProjectWork` looks at the card, works out what is missing and does only that. Running it twice, or stopping after any step and starting again, ends with the same files as running it once. Most of it works this way today: a second load finds nothing to do, and an archive that exists already is not written again. A save always writes, because each Elektron save has a new stamp and our file must carry it.

Writing the new file and deleting an old copy stay one task. Splitting them was tried and undone (2026-12-21): after a rename whose delete failed, the next save archived the old file in place of deleting it. As one task, a failed delete makes the next save write the project again, which ends with the right files.

## 3. Files

```text
before                                   after
src/project.rs, src/engine/mod.rs        src/project_service.rs    the one root
src/engine/bound/                        src/current_project/
src/engine/{queue,scan,plan,task,        src/project_work/         the same files, one folder
  clock,job,writer,buffer,pending}.rs
src/engine/restore/                      src/module_restore/
src/engine/browse/                       src/project_browser/
src/engine/carry.rs                      src/carry.rs
src/engine/env.rs                        src/env.rs                the types of restore move to restore
src/dkp.rs, src/dkp/                     src/dkp/                  unchanged
src/name.rs                              src/store_name.rs
```

`lib.rs` exports what `dks` and the tests use, not everything. `Request` types replace the long argument lists of `settings` and `read`. `SLOTS` replaces the written-out 128.

## 4. What must not change

- **Every byte on the card:** the `.dkp` file, the file names, and when a save happens.
- **The bytes carried through a reload** (version 3), so that a service update keeps unsaved changes.
- The order of work in one pass, and every retry and wait time.
- The settings calls (`get`, `put`, `remove`). They move with `CurrentProject` and are otherwise left for PR 2b, which gives settings one interface.

## 5. Tests

First, for what has none: a fixed byte example of the reload state, the offsets that the assembly hooks write to, and the rule above: for load, save, clear, paste and rename, the work run twice, and stopped after each step and started again. A test that shows a fault goes to Em before anything about saving changes. The other tests, about 3,600 lines over fakes, already record the behaviour. They must pass with only names and imports changed. A test that needs more than that stops the work.

*Proof:* `moved-lines` and `objdiff` for the moves. In the shared device run: save, load, switch project, and reload the service with unsaved changes.

**Order of the commits:** the tests; folders and names; the browser separated; the two roots merged; argument types and the constant; README.

**Measures:** two roots to one; forwarded calls from 12 to none; exported names from about 100 to what is used; loops to none; no more memory, at most +2 KB of code.

## 6. Seen on the way, not changed here

- A setting changed between picking another project and the new one being loaded goes to the old project's data in memory, which is then replaced. The card's copy keeps it. PR 2b should decide what is right.
