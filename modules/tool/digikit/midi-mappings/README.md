# digikit/midi-mappings

The MIDI mappings in the DIGIKIT menu, and LEARN. It runs on the Digitakt II, the Digitone II and the Syntakt. A run-time module (`.dkm`); it needs `core/ui` and `core/services/midi`. It is not loaded by default. The service owns the mappings, but the loader loads a service only while a module needs it: without a module that calls it, no mapping works.

## On the device

DIGIKIT > MIDI Mappings opens the list. It shows the mappings by track (FX after the tracks), then the mappings of actions by module. The row at the cursor opens: source (`CC 74`, `NRPN 1:20`, `NOTE C5`), channel, name of the knob or action, and a state line when the mapping does not work (`MODULE NOT LOADED`, `OTHER MACHINE`, `CANNOT BE USED`).

| Key | Function |
| --- | --- |
| UP, DOWN, level encoder | move; with FUNC, one screen |
| RIGHT | menu: LEARN KNOB, LEARN ACTION, DELETE. DELETE takes the mapping under the cursor at the time the menu opened |
| LEFT | the filter: ALL, then the tracks, FX and modules that have mappings |
| FUNC + NO | delete the mapping at the cursor |
| NO | back or close |

LEARN ACTION shows the actions of the loaded modules by module, with the source of an action that has one (`NO ACTIONS` when there is none). YES picks: the header names the action for a second, then asks for the control (a control change, an NRPN or a note: `SEND A NOTE OR CC`). LEARN closes the menus and shows its step over the page of the firmware (with FUNC down the menus stay, because FUNC + SETTINGS saves the project). After a change of track or of page the header of the firmware shows for a second. The steps: press a knob (`PRESS A KNOB`), then move a control of the MIDI controller (`MOVE A CONTROL`). The service saves the mapping (`CC 74 SAVED`) and waits for the next knob. A knob that cannot be mapped is refused with a short text. A tap of NO ends LEARN; where NO cannot blink (Syntakt), the header says `NO: CANCEL` after a moment. LEARN does not stay on unseen: when the header cannot open, or the module is unloaded, LEARN ends; and the service ends it one second after the header stops asking (`dk_midi_learn_show`). The Workbench page only reads the state, which does not keep LEARN on. A start while the header is closing is refused (`TRY AGAIN`).

## Controls

A control is a control change (CC), an NRPN or a note. A note starts actions only. CC 98 to 101 cannot be mapped: the MIDI standard reserves them to choose NRPN and RPN numbers. CC 6, 38, 96 and 97 are ordinary controls while no NRPN or RPN number is chosen on their channel. A saved mapping on CC 98 to 101 stays in the list and does nothing; you can delete it.

## Workbench page

The page of the module lists the same mappings by track, changes FROM, TO, channel and CC number, deletes, and starts and stops LEARN. It has no rule of its own; the device answers the queries of `workbench/midi_mappings.proto`. A change and a delete send the record that the page saw to the service, which refuses a slot that holds a different mapping by then (`MAPPING CHANGED`). The device does the same with the row under the cursor. `preview.ts` answers with sample data.

## State and code

The module saves nothing: the mappings and LEARN belong to the midi service.

| File | Owns |
| --- | --- |
| `mapping_list.c` | the mappings as the service lists them, in the order of the screen |
| `action_list.c` | the actions of the loaded modules, as the midi service lists them from the core |
| `action_picker.c` | the list that LEARN ACTION opens |
| `dk/platform/menu_exit.h` | the way out of the menus for LEARN (shared, from the SDK) |
| `mapping_rows.c` | the rows of the detail list over the list: all of it or one group, with headings |
| `mapping_info.c`, `mapping_text.c` | the name and the state of a mapping, and its texts |
| `mapping_refusal.c` | why the service did not do a thing, and the words for it |
| `mapping_menu.c`, `group_filter.c`, `panel_cursor.c` | the two side panels and their cursor |
| `mapping_page.c` | the page: what each key does |
| `mapping_fill.c`, `mapping_screen.c` | the draw |
| `learn_steps.c` | what the header says for a state of LEARN, and for how long |
| `learn_screen.c`, `learn_view.c` | the header over the page, an overlay view |
| `mappings_view.c` | the page as a view |
| `mapping_queries.c`, `learn_queries.c`, `query_names.c` | the Workbench queries of the list, of LEARN, and the names of their replies |

Tests: `tests/logic.hostc.test.ts` (the pure parts), `tests/midi-mappings.page.test.ts` (the page), the stories `mappings-*` (`sdk/stories/scenarios/midi_mappings.c`) and `tests/midi-mappings.device.test.ts`.
