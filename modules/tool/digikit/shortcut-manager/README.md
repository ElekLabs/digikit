# digikit/shortcut-manager

Shows the shortcuts of all loaded modules and changes their keys. It runs on the Digitakt II, the Digitone II and the Syntakt. A run-time module (`.dkm`); it needs `core/ui` and `core/services/shortcuts`. It is not loaded by default: keys that were saved work without it.

- DIGIKIT > Shortcut Manager opens the page: one row for each module that has actions, with the number of its actions. [YES] or [RIGHT] opens a module; [NO] goes back, and closes the page from the list of modules.
- A row of an action shows its label, a mark and its keys: `!` the keys clash or there is no room for them, `*` the device uses them too, `P` the action works on one page only, `+` you chose the keys.
- [YES] on an action records new keys: hold a key and press another. [NO] cancels. For keys that the device uses, the stock dialog asks `USED BY <name>` / `USE ANYWAY?`. Then `EVERY PROJECT` or `THIS PROJECT` (save the project to keep it).
- [FUNC] + [NO] on an action gives it the module's keys again.

The bottom line says why a change was not saved (`NOT SAVED: NO PROJECT`, `NO ROOM`, `MODULE GONE`, `UPDATE DIGIKIT`, `SHORTCUTS FULL`, `CARD ERROR`, `WRONG KEYS`, `TRY AGAIN`, or `SAVED, NOT IN THIS PROJECT`).

## Workbench page

The page of the module in the Workbench lists the same actions and changes their keys without a capture: the keys are chosen from two lists. It has no rule of its own; the device answers the five queries of `workbench/shortcuts.proto`:

- `List`: the actions, seven at a time, with the keys, the marks, and what the device does with the keys.
- `Keys`: the keys of this device with their names (the names of the device page), then its key groups. A single key can be held or pressed; a group can only be pressed. An action takes a group or one key, as its default keys do; one whose group this device lacks has no keys to choose.
- `Check`: what keys would do before a save: the action that has them, what the device does with them, and whether a project can take them.
- `Save` and `Reset`: the change of the device page, with the same reasons for a refusal.

The queries start and end no recording. A change on one side shows on the other: the device page reads its list again when the revision moves, and the page reads again by itself. `preview.ts` answers them with sample data.

## State and code

The module keeps no rule or saved state of the shortcuts: the runtime's binding list and the shortcuts service own them. Where the shortcuts service is missing or older than 0.13.3, the device refuses the module: it has no row in DIGIKIT, and MODULES shows why it did not load.

Code: `shortcut_page.c` (what the page does, with no firmware call), `shortcut_list.c` and `key_text.c` (the rows), `page_lists.c` (the cursors, one `dk_focus` for each list), `shortcuts_fill.c` and `shortcuts_screen.c` (the draw), `shortcuts_view.c` (the view). For the Workbench: `shortcut_queries.c` (the handlers), `shortcut_query.c` (text fields and the keys of the device) and `save_refusal.c` (why a change was not saved, also for the page).

Tests: `pnpm nx:pilot run digikit/shortcut-manager:test-host` builds the drivers of the page, the rows, the query handlers and the init with `cc` and runs them. The screens are stories (`mise run stories`, `shortcut-manager-scenario-*`). The handlers run over the fake service; `dk_shortcuts_check` over the real service is an assembly test of the runtime with the fixture `test/shortcut-calls`. Page tests: `tests/shortcut-manager.page.test.ts`.
