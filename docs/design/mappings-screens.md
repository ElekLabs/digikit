# Mappings screens

Reference for the build. The pictures are stories in [mappings.c](../../sdk/stories/scenarios/mappings.c); the drawing code is in
[screens.h](../../sdk/stories/scenarios/mappings-look/screens.h). This is prototype code on `lane/mappings-look`. Do not merge it.

## Words

- MAPPING: the link between a source and a target.
- KNOB: on the device. CONTROL: on the controller.
- CHAN, CC and NRPN are the stock words.

NO ends learn; its key is lit where the device can do that, else the header shows NO: END after a moment without input.
Which devices can light the key is under check.

## List

| Story | Shows | Keys | Encoders | Texts |
| --- | --- | --- | --- | --- |
| [mappings-list](../../sdk/stories/golden/dt2/mappings-list.png) | Group, opened mapping, next mappings. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | TRACK 1, CC 74, CHAN 1 |
| [mappings-list-signal](../../sdk/stories/golden/dt2/mappings-list-signal.png) | A message came in for the opened mapping: small square after the source. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none |  |
| [mappings-list-sources](../../sdk/stories/golden/dt2/mappings-list-sources.png) | Keys, NOTE, NRPN and CC sources. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | TRK + PAGE, NOTE C3, NRPN 1:20 |
| [mappings-list-long](../../sdk/stories/golden/dt2/mappings-list-long.png) | Longest name and source. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | NRPN 127:127, CHAN 16 |
| [mappings-list-clash](../../sdk/stories/golden/dt2/mappings-list-clash.png) | The control had a different function before. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | REPLACES FILTER FREQ |
| [mappings-list-missing](../../sdk/stories/golden/dt2/mappings-list-missing.png) | The module is not loaded. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | MODULE NOT LOADED |
| [mappings-list-default](../../sdk/stories/golden/dt2/mappings-list-default.png) | A module default that the user did not change. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | MODULE DEFAULT |
| [mappings-list-project](../../sdk/stories/golden/dt2/mappings-list-project.png) | A mapping that the project holds. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | SAVED IN PROJECT |
| [mappings-list-idle](../../sdk/stories/golden/dt2/mappings-list-idle.png) | After a moment without input. | UP, DOWN, level encoder: move. FUNC+UP, FUNC+DOWN: move one screen. YES: open. NO: close. LEFT: filter. RIGHT: learn menu. FUNC+NO: delete (module default: reset). | none | LEARN |
| [mappings-list-filter](../../sdk/stories/golden/dt2/mappings-list-filter.png) | Filter panel. | UP, DOWN: move. YES: set or clear. RIGHT, NO: close. | none | KEYS, CC, NRPN, NOTE |
| [mappings-list-empty](../../sdk/stories/golden/dt2/mappings-list-empty.png) | No mappings. | RIGHT: learn menu. NO: close. | none | NO MAPPINGS, LEARN |

## One mapping

| Story | Shows | Keys | Encoders | Texts |
| --- | --- | --- | --- | --- |
| [mappings-one](../../sdk/stories/golden/dt2/mappings-one.png) | Knob with its range, source, settings. | RIGHT: menu. NO: back. | A: FROM. B: TO. C: CHAN. D: SAVED IN. | FROM, TO, CHAN, SAVED IN, DEVICE, MENU |
| [mappings-one-turn](../../sdk/stories/golden/dt2/mappings-one-turn.png) | An encoder turns: its cell is inverted. | RIGHT: menu. NO: back. | As above. | PROJECT |
| [mappings-one-menu](../../sdk/stories/golden/dt2/mappings-one-menu.png) | Menu panel. | UP, DOWN: move. YES: select. LEFT, NO: close. | none | LEARN AGAIN, RENAME, DELETE |

## Learn

| Story | Shows | Keys | Encoders | Texts |
| --- | --- | --- | --- | --- |
| [mappings-learn-menu](../../sdk/stories/golden/dt2/mappings-learn-menu.png) | RIGHT in the list. | UP, DOWN: move. YES: select. LEFT, NO: close. | none | LEARN KNOB, LEARN ACTION |
| [mappings-learn-actions](../../sdk/stories/golden/dt2/mappings-learn-actions.png) | Actions of the loaded modules, by module. A module with no action is not shown. | UP, DOWN, level encoder: move. YES: learn this action. NO: back to the list. | none | MANTRA PLAYER, TRACK MANAGER |
| [mappings-learn-actions-next](../../sdk/stories/golden/dt2/mappings-learn-actions-next.png) | An action with no mapping has no source. | UP, DOWN, level encoder: move. YES: learn this action. NO: back to the list. | none |  |
| [mappings-learn-actions-empty](../../sdk/stories/golden/dt2/mappings-learn-actions-empty.png) | No loaded module has an action. | NO: back to the list. | none | NO ACTIONS |
| [mappings-learn-1](../../sdk/stories/golden/dt2/mappings-learn-1.png) | Step 1. The words replace the header of the stock page. | NO: end learn. Page and track keys operate as usual. | Turn the knob to map. | TURN A KNOB |
| [mappings-learn-2-page](../../sdk/stories/golden/dt2/mappings-learn-2-page.png) | The page or track changed: the stock header shows for 1 second. | NO: end learn. Page and track keys operate as usual. | As above. | stock header |
| [mappings-learn-3](../../sdk/stories/golden/dt2/mappings-learn-3.png) | Step 2. | NO: end learn. Page and track keys operate as usual. | none | MOVE A CONTROL |
| [mappings-learn-4-saved](../../sdk/stories/golden/dt2/mappings-learn-4-saved.png) | Saved. | NO: end learn. Page and track keys operate as usual. | none | CC 74 SAVED |
| [mappings-learn-action-1](../../sdk/stories/golden/dt2/mappings-learn-action-1.png) | After YES on an action: its name for 1 second. | NO: end learn. Page and track keys operate as usual. | none | the action name |
| [mappings-learn-action-2](../../sdk/stories/golden/dt2/mappings-learn-action-2.png) | Step 2. | NO: end learn. Page and track keys operate as usual. | none | MOVE A CONTROL |
| [mappings-learn-action-3](../../sdk/stories/golden/dt2/mappings-learn-action-3.png) | Saved. | NO: end learn. Page and track keys operate as usual. | none | CC 80 SAVED |
| [mappings-learn-end-hint](../../sdk/stories/golden/dt2/mappings-learn-end-hint.png) | Only where the NO key cannot light. | NO: end learn. Page and track keys operate as usual. | none | NO: END |
| [mappings-learn-full](../../sdk/stories/golden/dt2/mappings-learn-full.png) | No space for one more mapping. | NO: end learn. Page and track keys operate as usual. | none | LIST FULL |

## Changed texts

| Old | New | Where |
| --- | --- | --- |
| ALSO ON FILTER FREQ / THIS ONE WINS | REPLACES FILTER FREQ | list, opened row |
| CH 16 | CHAN 16 (the stock word) | list |
| SAVE | SAVED IN | one mapping |
| arrow with no word | MENU | one mapping |
| LEARN | LEARN KNOB, LEARN ACTION | learn menu |
| MOVE A CONTROLLER | MOVE A CONTROL | learn |
| FREQ = CC 74 | CC 74 SAVED | learn |
| NOT SAVED: FULL (64) | LIST FULL | learn |
| NO END | NO: END | learn, only where the key cannot light |
| (new) | MODULE DEFAULT, SAVED IN PROJECT, NO ACTIONS | list, actions |

## Size of the drawing code

m68k, `-Os`. Run `sh sdk/stories/scenarios/mappings-look/measure.sh`. Each line includes the shared helpers that the screen uses, so the lines do not add up.

| Screens | Code (bytes) | Strings (bytes) |
| --- | --- | --- |
| list | 1214 | 8 |
| action list | 1176 | 13 |
| mapping page | 1040 | 27 |
| learn header | 290 | 0 |
| empty | 724 | 18 |
| all | 3038 | 58 |

The numbers do not include the screen logic, the mapping data, or the catalogue side panel and scroll bar, which the system package holds.
The message square costs about 30 bytes (estimate).

## Not designed

- The one-mapping page for a key or action mapping (no range).
- The RENAME screen (the text entry component).
