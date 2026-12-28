# MIDI mappings and shortcut manager screens

Reference for the build. Two screens with one look: MIDI MAPPINGS (CC, NRPN and notes to knobs and actions) and the
shortcut manager (keys to actions). The pictures are stories in [mappings.c](../../sdk/stories/scenarios/mappings.c) and
[shortcuts.c](../../sdk/stories/scenarios/shortcuts.c). This is prototype code on `lane/mappings-look`. Do not merge it.

## Words

- MAPPING: a CC, NRPN or note and its target. SHORTCUT: keys for an action.
- KNOB: on the device. CONTROL: on the controller. ACTION: a function of a module.
- EVERY PROJECT, THIS PROJECT: where a change is saved (the words of the shortcut manager).

NO ends learn; its key is lit where the device can do that, else the header shows NO: CANCEL after a moment without input.

## Catalogue entries (proposed for design-system.md section 17)

| Component | Role | A caller gives | Prototype |
| --- | --- | --- | --- |
| Open list (`open_list`) | grouped rows; the chosen row opens; with its filter panel | groups and rows (name, value or keys, corner text, state line, alert), cursor, note, step, signal; the words of an empty list | [open_list.h](../../sdk/stories/scenarios/mappings-look/open_list.h) |
| Step header (`step_header`) | a few words and the step squares, on a title row or over a stock page | icon or none, words, step (0 to 3), over a page or not | [step_header.h](../../sdk/stories/scenarios/mappings-look/step_header.h) |
| Key caps (`key_caps`) | a key chord | held key, pressed key; small or large | [key_caps.h](../../sdk/stories/scenarios/mappings-look/key_caps.h) |

The menu is the side panel component and the scroll bar is the scroll bar component, both as they are. The cursor is the
list behaviour (`ListCursor`). A long name scrolls with the scroll text component.

## Keys, the same on both screens

| Key | Function |
| --- | --- |
| UP, DOWN, level encoder | move |
| FUNC + UP, FUNC + DOWN | move one screen |
| YES | MIDI: open the mapping. Shortcut: change the keys |
| RIGHT | the panel with the actions |
| LEFT | the panel that narrows the list |
| NO | back, close or cancel |
| FUNC + NO | MIDI: delete (module default: reset). Shortcut: reset |

"List keys" below means these.

Rule for all lists: LEFT opens the panel that narrows the list, RIGHT the panel with the actions. FUNC + UP and
FUNC + DOWN move a screen, as in every list of the catalogue; there is no jump by group.

## Filter

- One group only (one module, one track): LEFT does nothing.
- A narrowed list has ONLY before its heading. To show all: LEFT, then ALL.
- The choice is not kept when the screen closes.
- The panel is the side panel component with a width of 69 pixels. A panel entry that does not fit is cut.

## Two cases that are not the same

- REPLACES: the control or the keys did something else before; now they do this.
- KEYS TAKEN: another action keeps the keys; they do nothing for this one (the first owner in load order wins).

## MIDI mappings

| Story | Shows | Keys and encoders | Texts |
| --- | --- | --- | --- |
| [mappings-list](../../sdk/stories/golden/dt2/mappings-list.png) | Group, opened mapping, next mappings. | List keys | TRACK 1, CC 74, CHAN 1 |
| [mappings-list-signal](../../sdk/stories/golden/dt2/mappings-list-signal.png) | A message came in for the opened mapping: small square. | List keys |  |
| [mappings-list-sources](../../sdk/stories/golden/dt2/mappings-list-sources.png) | NOTE, NRPN and CC sources. | List keys | NOTE C3, NRPN 1:20 |
| [mappings-list-long](../../sdk/stories/golden/dt2/mappings-list-long.png) | Longest name and source. | List keys | NRPN 127:127, CHAN 16 |
| [mappings-list-clash](../../sdk/stories/golden/dt2/mappings-list-clash.png) | The control had a different function before. | List keys | REPLACES FILTER FREQ |
| [mappings-list-missing](../../sdk/stories/golden/dt2/mappings-list-missing.png) | The module is not loaded. | List keys | MODULE NOT LOADED |
| [mappings-list-default](../../sdk/stories/golden/dt2/mappings-list-default.png) | A module default that the user did not change. | List keys | MODULE DEFAULT |
| [mappings-list-project](../../sdk/stories/golden/dt2/mappings-list-project.png) | A mapping of this project only. | List keys | THIS PROJECT |
| [mappings-list-filter](../../sdk/stories/golden/dt2/mappings-list-filter.png) | The filter: ALL, tracks, FX, modules (for actions). It opens on the group of the cursor. A long name scrolls. | UP, DOWN: move in the panel; the list beside it shows that group. YES, RIGHT: go to the list. NO: close, keep the choice from before. | ALL, group names |
| [mappings-list-only](../../sdk/stories/golden/dt2/mappings-list-only.png) | Narrowed to one group. | List keys | ONLY <group> |
| [mappings-list-idle](../../sdk/stories/golden/dt2/mappings-list-idle.png) | After a moment without input. | List keys | LEARN |
| [mappings-list-empty](../../sdk/stories/golden/dt2/mappings-list-empty.png) | No mappings. | RIGHT: menu. NO: close. | NO MAPPINGS, LEARN |
| [mappings-one](../../sdk/stories/golden/dt2/mappings-one.png) | Knob with its range, source, settings. | Encoders: A FROM, B TO, C CHAN, D PROJECT. RIGHT: menu. NO: back. | FROM, TO, CHAN, EVERY PROJECT, MENU |
| [mappings-one-action](../../sdk/stories/golden/dt2/mappings-one-action.png) | The target is an action: no dial. | Encoders: C CHAN, D PROJECT. RIGHT: menu. NO: back. |  |
| [mappings-one-turn](../../sdk/stories/golden/dt2/mappings-one-turn.png) | An encoder turns: its cell is inverted. | As mappings-one. | THIS PROJECT |
| [mappings-one-menu](../../sdk/stories/golden/dt2/mappings-one-menu.png) | Menu. | UP, DOWN: move. YES: select. LEFT, NO: close. | LEARN AGAIN, RENAME, DELETE |
| [mappings-learn-menu](../../sdk/stories/golden/dt2/mappings-learn-menu.png) | RIGHT in the list. | UP, DOWN: move. YES: select. LEFT, NO: close. | LEARN KNOB, LEARN ACTION |
| [mappings-learn-actions](../../sdk/stories/golden/dt2/mappings-learn-actions.png) | Actions by module. A module with no action is not shown. | UP, DOWN: move. YES: learn. NO: back. | MANTRA PLAYER |
| [mappings-learn-actions-next](../../sdk/stories/golden/dt2/mappings-learn-actions-next.png) | An action with a source. | As above. |  |
| [mappings-learn-actions-empty](../../sdk/stories/golden/dt2/mappings-learn-actions-empty.png) | No loaded module has an action. | NO: back. | NO ACTIONS |
| [mappings-learn-1](../../sdk/stories/golden/dt2/mappings-learn-1.png) | Step 1. The words replace the header of the stock page. | NO: cancel learn. Page and track keys operate as usual. Turn the knob to map. | TURN A KNOB |
| [mappings-learn-2-page](../../sdk/stories/golden/dt2/mappings-learn-2-page.png) | Page or track changed: the stock header shows for 1 second. | NO: cancel learn. Page and track keys operate as usual. |  |
| [mappings-learn-3](../../sdk/stories/golden/dt2/mappings-learn-3.png) | Step 2. | NO: cancel learn. Page and track keys operate as usual. | MOVE A CONTROL |
| [mappings-learn-4-saved](../../sdk/stories/golden/dt2/mappings-learn-4-saved.png) | Saved. | NO: cancel learn. Page and track keys operate as usual. | CC 74 SAVED |
| [mappings-learn-action-1](../../sdk/stories/golden/dt2/mappings-learn-action-1.png) | After YES on an action: its name for 1 second. | NO: cancel learn. Page and track keys operate as usual. | the action name |
| [mappings-learn-action-2](../../sdk/stories/golden/dt2/mappings-learn-action-2.png) | Step 2. | NO: cancel learn. Page and track keys operate as usual. | MOVE A CONTROL |
| [mappings-learn-action-3](../../sdk/stories/golden/dt2/mappings-learn-action-3.png) | Saved. | NO: cancel learn. Page and track keys operate as usual. | CC 80 SAVED |
| [mappings-learn-end-hint](../../sdk/stories/golden/dt2/mappings-learn-end-hint.png) | Only where the NO key cannot light. | NO: cancel learn. Page and track keys operate as usual. | NO: CANCEL |
| [mappings-learn-full](../../sdk/stories/golden/dt2/mappings-learn-full.png) | No space for one more mapping. | NO: cancel learn. Page and track keys operate as usual. | LIST FULL |

## Shortcut manager

| Story | Shows | Keys and encoders | Texts |
| --- | --- | --- | --- |
| [shortcuts-list](../../sdk/stories/golden/dt2/shortcuts-list.png) | Actions of the loaded modules, by module, with their keys. | List keys | module and action names |
| [shortcuts-list-filter](../../sdk/stories/golden/dt2/shortcuts-list-filter.png) | The filter: ALL, then the modules that have actions. | UP, DOWN: move in the panel; the list beside it shows that group. YES, RIGHT: go to the list. NO: close, keep the choice from before. | ALL, module names |
| [shortcuts-list-only](../../sdk/stories/golden/dt2/shortcuts-list-only.png) | Narrowed to one module. | List keys | ONLY <module> |
| [shortcuts-list-long](../../sdk/stories/golden/dt2/shortcuts-list-long.png) | A long name scrolls in its row. | List keys |  |
| [shortcuts-list-changed](../../sdk/stories/golden/dt2/shortcuts-list-changed.png) | Keys that the user set. | List keys | CHANGED |
| [shortcuts-list-device](../../sdk/stories/golden/dt2/shortcuts-list-device.png) | The device uses these keys too. | List keys | DEVICE USES THESE KEYS |
| [shortcuts-list-taken](../../sdk/stories/golden/dt2/shortcuts-list-taken.png) | Another action has these keys, so they do nothing for this one. `!` in a closed row. | List keys | KEYS TAKEN (or NO ROOM) |
| [shortcuts-list-page](../../sdk/stories/golden/dt2/shortcuts-list-page.png) | The action works on one page only. | List keys | MODULE PAGE ONLY |
| [shortcuts-list-none](../../sdk/stories/golden/dt2/shortcuts-list-none.png) | This device cannot have keys for the action. YES does nothing. | List keys | NOT ON THIS DEVICE |
| [shortcuts-menu](../../sdk/stories/golden/dt2/shortcuts-menu.png) | Menu. RESET only for changed keys. | UP, DOWN: move. YES: select. LEFT, NO: close. | CHANGE KEYS, RESET |
| [shortcuts-press](../../sdk/stories/golden/dt2/shortcuts-press.png) | Wait for the new keys. | Hold a key and press another. NO: cancel. | PRESS THE NEW KEYS, NOW, NO: CANCEL |
| [shortcuts-press-replaces](../../sdk/stories/golden/dt2/shortcuts-press-replaces.png) | The device uses the new keys. | YES: use. NO: cancel. | REPLACES <name>, YES: USE, NO: CANCEL |
| [shortcuts-press-save-for](../../sdk/stories/golden/dt2/shortcuts-press-save-for.png) | Where to save, when a project can hold keys. | UP, DOWN: move. YES: save. NO: cancel. | SAVE <keys> FOR, EVERY PROJECT, THIS PROJECT |
| [shortcuts-note-project](../../sdk/stories/golden/dt2/shortcuts-note-project.png) | The change is in the project. Shown until the next key. | Any key. | SAVE PROJECT TO KEEP |
| [shortcuts-note-refused](../../sdk/stories/golden/dt2/shortcuts-note-refused.png) | Why a change was not saved. Shown until the next key. | Any key. | see below |
| [shortcuts-empty](../../sdk/stories/golden/dt2/shortcuts-empty.png) | No loaded module has an action. | NO: close. | NO ACTIONS |

### Other states

| Story | Shows | Keys and encoders | Texts |
| --- | --- | --- | --- |
| [shortcuts-state-page](../../sdk/stories/golden/dt2/shortcuts-state-page.png) | The action works on its module's page only (mark P today). | List keys | MODULE PAGE ONLY |
| [shortcuts-state-no-group](../../sdk/stories/golden/dt2/shortcuts-state-no-group.png) | A key group that this device does not have. The keys cannot be changed. | List keys | NOT ON THIS DEVICE |
| [shortcuts-state-group](../../sdk/stories/golden/dt2/shortcuts-state-group.png) | A key group in one cap. | List keys | TRIG 1-16 |
| [shortcuts-state-no-keys](../../sdk/stories/golden/dt2/shortcuts-state-no-keys.png) | An action with no keys. YES takes new keys. | List keys | NO KEYS |
| [shortcuts-state-label-src](../../sdk/stories/golden/dt2/shortcuts-state-label-src.png) | Key caps show what the panel prints (dk_key_label). DN2 picture. | List keys | SYN |
| [shortcuts-state-label-mod](../../sdk/stories/golden/dt2/shortcuts-state-label-mod.png) | The same, Syntakt picture. | List keys | LFO |
| [shortcuts-state-save-project](../../sdk/stories/golden/dt2/shortcuts-state-save-project.png) | The change is in the project; it stays only if the project is saved. | Any key. | SAVE PROJECT TO KEEP |
| [shortcuts-state-old-keys](../../sdk/stories/golden/dt2/shortcuts-state-old-keys.png) | Every project has the new keys; this project keeps its own. | Any key. | THIS PROJECT: OLD KEYS |
| [shortcuts-state-wrong-keys](../../sdk/stories/golden/dt2/shortcuts-state-wrong-keys.png) | One key for a group, a group for one key, or no key. | Any key. | NOT SAVED: WRONG KEYS |
| [shortcuts-state-no-project](../../sdk/stories/golden/dt2/shortcuts-state-no-project.png) | No project is open. | Any key. | NOT SAVED: NO PROJECT |
| [shortcuts-state-no-room](../../sdk/stories/golden/dt2/shortcuts-state-no-room.png) | The settings set is full. | Any key. | NOT SAVED: NO ROOM |
| [shortcuts-state-update](../../sdk/stories/golden/dt2/shortcuts-state-update.png) | The runtime on the device is too old. | Any key. | UPDATE DIGIKIT |
| [shortcuts-state-replaces-action](../../sdk/stories/golden/dt2/shortcuts-state-replaces-action.png) | Another action has the new keys (see below). | YES: use. NO: cancel. | REPLACES <action>, YES: USE, NO: CANCEL |
| [shortcuts-state-long-panel](../../sdk/stories/golden/dt2/shortcuts-state-long-panel.png) | A long module name scrolls in the panel and in the heading. | Panel keys. |  |

The other states are on out/mappings-look/shortcut-states.png.

**Needs a change in the service.** For REPLACES with another action: today the first owner in load order keeps
the keys, and nothing is asked. The screen needs the name of that action (`dk_shortcuts_check` gives its ids) and
the new choice must win.

A long panel entry: the side panel component cuts its entries. It must scroll the chosen one (the prototype gives it
the text from the scroll place). A header note has no icon where an icon would touch the opened row.

Reasons after `NOT SAVED:`: NO PROJECT, NO ROOM, NOT LOADED, CARD ERROR, WRONG KEYS, TRY AGAIN.
Also: UPDATE DIGIKIT, THIS PROJECT: OLD KEYS, NOTHING CHANGED.

## Changes to the shortcut manager of today

- One list with module headings replaces the list of modules. The number of actions of a module is not shown.
- The stock dialog for keys that the device uses becomes the REPLACES screen. YES and NO operate as before.
- The bottom line becomes the title row. The title SHORTCUTS is not shown.
- The Workbench page does not change.

## Changed texts

| Screen | Old | New |
| --- | --- | --- |
| MIDI | SAVED IN PROJECT | THIS PROJECT |
| MIDI | NO: END | NO: CANCEL |
| Shortcut | PRESS THE NEW KEYS  NO CANCELS | PRESS THE NEW KEYS / NO: CANCEL |
| Shortcut | USED BY <name> / USE ANYWAY? | REPLACES <name> / YES: USE |
| Shortcut | SAVE THE PROJECT TO KEEP IT | SAVE PROJECT TO KEEP |
| Shortcut | NOT SAVED: MODULE GONE | NOT SAVED: NOT LOADED |
| Shortcut | NOT SAVED: SHORTCUTS FULL | LIST FULL |
| Shortcut | NOT SAVED: UPDATE DIGIKIT | UPDATE DIGIKIT |
| Shortcut | SAVED, NOT IN THIS PROJECT | THIS PROJECT: OLD KEYS |
| Shortcut | marks * P + and ! | words in the opened row (KEYS TAKEN for !); `!` also in a closed row |
| MIDI | PROJECT / EVERY | EVERY / PROJECT (reads EVERY PROJECT) |

## Size of the drawing code

m68k, `-Os`. Run `sh sdk/stories/scenarios/mappings-look/measure.sh`.

| Part | Code (bytes) |
| --- | --- |
| common entries | 2798 |
| MIDI mappings, own | 1518 |
| shortcut manager, own | 546 |
| all | 4822 |

If the common entries are in the system package, each module holds its own part only. The numbers do not include
strings, screen logic, data, or the side panel and scroll bar.

## Not designed

- The RENAME screen (the text entry component).
- A key clash with another action at the time of the new keys: today it saves with no question (only device keys ask).
