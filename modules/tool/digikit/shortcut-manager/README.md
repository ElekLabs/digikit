# digikit/shortcut-manager

Shows the shortcuts of all loaded modules and changes their keys. It runs on the Digitakt II, the Digitone II and the Syntakt. A run-time module (`.dkm`); it needs `core/ui` and `core/services/shortcuts`. It is not loaded by default: keys that were saved work without it.

- DIGIKIT > Shortcut Manager opens the page: one row for each module that has actions, with the number of its actions. [YES] or [RIGHT] opens a module; [NO] goes back, and closes the page from the list of modules.
- A row of an action shows its label, a mark and its keys: `!` the keys clash or there is no room for them, `*` the device uses them too, `P` the action works on one page only, `+` you chose the keys.
- [YES] on an action records new keys: hold a key and press another. [NO] cancels. For keys that the device uses, the stock dialog asks `USED BY <name>` / `USE ANYWAY?`. Then `EVERY PROJECT` or `THIS PROJECT` (save the project to keep it).
- [FUNC] + [NO] on an action gives it the module's keys again.

The bottom line says why a change was not saved (`NOT SAVED: NO PROJECT`, `NO ROOM`, `MODULE GONE`, `UPDATE DIGIKIT`, `SHORTCUTS FULL`, `CARD ERROR`, `TRY AGAIN`, or `SAVED, NOT IN THIS PROJECT`).

The module keeps no rule or saved state of the shortcuts: the runtime's binding list and the shortcuts service own them. Where the shortcuts service is missing or older than 0.13.2, the device refuses the module: it has no row in DIGIKIT, and MODULES shows why it did not load.

Code: `shortcut_page.c` (what the page does, with no firmware call), `shortcut_list.c` and `key_text.c` (the rows), `page_lists.c` (the cursors, one `dk_focus` for each list), `shortcuts_fill.c` and `shortcuts_screen.c` (the draw), `shortcuts_view.c` (the view).

Tests: `pnpm nx:pilot run digikit/shortcut-manager:test-host` builds the drivers of the page and the rows with `cc` and runs them. The screens are stories (`mise run stories`, `shortcut-manager-scenario-*`).
