# Stock side panels, browsers, tags and the view inventory (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** confirmed by a second agent against image bytes, **[D]** read once here, **[O]** open, **[C]** corrects the first study. Date 2026-12-15.
Addresses are DT2 1.17 unless named. Key ids: DT2 and DN2 PRESET 7, NO 12, LEFT 13, DOWN 14, RIGHT 15, FUNC 17, TRIG1..16 = 0x19..0x28; ST has other ids (finding 202).
Why it matters: the DIGIKIT menu redesign wants a LEFT panel with a filter, and later tags (docs/plans/module-tags.md). Findings 200 to 203 hold the layout and key facts this builds on.

## Result

- **[V] The side panels are per instance.** `MenuWithPopoutSideBarsView` (ctor 0x40115f7a) takes `has_left` (+0x544) and `has_right` (+0x545) as arguments. Only SoundManager, KitManager and ProjectManager derive from it (ST has no KitManager). The three manager instances (PRESET MANAGER 0x40091cae, PRESET pool 0x40091d90, KIT MANAGER 0x40091e78) pass both panels. Pick and destination views pass less: SoundBrowser (0x400ad5b6) and KitBrowser (0x4008f36c) have a left panel only; "SAVE TRACK %d PRESET" (0x40091318), "SAVE P-LOCK AS PRESET" (0x40071f1a) and the kit destination (0x4009146e) also have left only. A SoundBrowser inherits the right-panel builder but RIGHT never opens it. **[C]** the first study said all instances have both.
- **[V] Open and close.** LEFT at the main list opens the left panel (calls slot 42, needs `has_left`). RIGHT at the main list opens the right panel (calls slot 41, needs `has_right`). **[C]** RIGHT is not gated on one checked row: with exactly one row checked, the cursor first moves to that row; then the panel always opens. Slot 41 (0x400b346a, 3688 B) changes its rows by checked count. From a panel, the opposite arrow returns to the list. NO on a panel returns to the list; NO on the list closes the view (the base handler, 0x401160bc). In the left panel LEFT does nothing. With the bank overlay up, LEFT and RIGHT step the bank instead.
- **[V] FUNC+NO with a search active clears it** (toast `SEARCH CLEARED`; DT2 and DN2; handler 0x400b5fbe). ST has no such string; its search path is **[O]**.
- **[V] Left panel items, in order, DT2** (slot 42, 0x400b2bc2, 1704 B; strict-equal on DN2): ADD TO PRESET POOL, VIEW POOL / VIEW +DRIVE (`[VIEW]`), SEL BANK, SORT ABC / SORT 123, FILTER, SEARCH, SHOW ALL SLOTS (tick). SORT is always there. Every other item except VIEW needs the current library to be the +Drive library (`+0x58c == +0x594`), so in LOAD only SORT and SEL BANK show; VIEW needs `+0x599`; SHOW ALL SLOTS also needs `+0x5aa`. The public manuals agree. **[C]** the first study missed ADD TO PRESET POOL and SHOW ALL SLOTS.
- **[V] The bank overlay** ("SELECT PRESET BANK:") is open or held for TRIG keys to count: TRIG 8 (key 0x20) = ALL, TRIG 9..16 = A..H (`bank = key - 0x21`, accepted -1..7). Encoder clicks 0x29..0x30 = banks A..H; the same click again = ALL. **[C]** the first study said TRIG 9..16 only.
- **[V] FILTER** (click 0x400b182c) rebuilds the panel as a sub-list: `<CLEAR>`, 32 checkable tags (names from the short table), one more item (string 0x40240da8, label not decoded **[O]**), NO TAG. YES toggles a tag; several can be on. The list builder (slot 40, 0x400b2734) tests a tag mask, a no-tag flag, the bank, the search string and the view per row.
- **[V] ST differences.** ST has SORT ABC / SORT 123, VIEW POOL / +DRIVE, NO TAG, `<CLEAR>` and ENTER SEARCH STRING. It lacks SEL BANK, SHOW ALL SLOTS, `SEARCH: "`, SEARCH CLEARED and YES:SEARCH, and its SoundManager draws no bank overlay. Its slot 42 is 948 B against 1704 B. **[C]** the first study said ST has no sort. The exact ST item list is **[O]**.
- **[V] TagSelector** (DT2 ctor 0x4010b1ee; paint 0x4010af2e, key 0x4010b914; paint strict-equal on DT2, DN2 and ST; key equal on DT2 and DN2, 548 B on ST). It takes a `std::map<Library::Fid, unsigned long>` and a commit function. The menu holds 36 items: `<SAVE>`, 32 tags, `<RESET>` (restores the copy taken at open), `<CLEAR>` (clears all 32 bits for every file), `<SAVE>`. The grid is 3 columns by 6 rows (18 visible, 32 at most), each cell a box and a name, cut at 35 px, with a scrollbar over 18. **[D]** The box is tri-state over the files being edited: none, some or all have the tag. Keys: UP and DOWN move 1 (FUNC held: one page of 6), LEFT and RIGHT move -6 and +6, YES (release) activates the item under the cursor, NO shows the "ABORTED" popup and closes without calling the commit. Activating either `<SAVE>` closes the view and calls the commit; the commit (0x400b7ac8) runs as a BgWorker job "Edit sound tags" behind a PLEASE WAIT popup (kits: "Edit kit tags", 0x4008dcbc). **[C]** the first study said the commit was a destructor path, and the mask `uint64_t`.
- **[V] The mask is 32 bits** (`unsigned long` on ColdFire; the lambdas test bit `1 << n` for n < 32), kept per library file id by the sound and kit libraries. Where each library keeps it is **[O]**. Sounds are tagged on all three devices, kits on DT2 and DN2. Samples and projects have no tags.
- **[V] Tag names are static, per device** (two 32-entry `std::string` tables built at start, not read from the card or the host). Only the first two tags show on a list row; the FILTER list uses the short table and the selector cells the long table (an index above 31 shows "?ERROR"). Nothing in them is user-editable. A second pair of tables serves the kit code (0x40990780, 0x40990804).
  - DT2, short (0x4099cbb0): KICK, SNAR, RIM, CLAP, TOM, PERC, HHAT, CYMB, COWB, SYNT, BASS, LEAD, PAD, TXTR, CHRD, SFX, ELEC, METL, ACOU, ATMO, NOIS, GLCH, HARD, SOFT, DARK, BRGT, VNTG, EPIC, FAIL, LOOP, MINE, FAV.
  - DT2, long (0x4099cc30): KICK, SNARE, RIMSHOT, CLAP, TOM, PERCUSSION, HI-HAT, CYMBAL, COWBELL, SYNTH, BASS, LEAD, PAD, TEXTURE, CHORD, SOUND FX, ELECTRONIC, METALLIC, ACOUSTIC, ATMOSPHERIC, NOISY, GLITCH, HARD, SOFT, DARK, BRIGHT, VINTAGE, EPIC, FAIL, LOOP, MINE, FAVOURITE.
  - DN2 (short 0x405c7a58, long 0x405c7adc; kit pair 0x405cdea4, 0x405cdf28): the set differs. Six names are swapped in: DEEP, BRASS, STRINGS, EVOLVING, EXPRESSIVE, ARPEGGIO. Which six drum names they replace was not recorded **[O]**. The DN2 manual adds an automatic MIDI tag on MIDI presets.
  - ST: a shorter set, 25 distinct strings **[D]**; the list was not written out **[O]**.
- **[V] Sample browser** (SampleManager over DesignerVerticalMenuView, DT2 only; key handler 0x400295b6). It has no tags and no search. RIGHT (no FUNC), with the file-menu flag (+0x3e8) and the list active, selects the one checked row and opens the file menu (`SampleBrowserPopupMenuView`, "SAMPLE FILE MENU": UPLOAD HERE, MOVE HERE, ABORT MOVE, LOAD TO PROJECT, SELECT UNUSED, DESELECT ALL, MOVE SELECTED, RENAME, CREATE FOLDER, DELETE FOLDER, REPLACE, UNLOAD, LOAD TO TRK %02d). The file-system select (`SampleFSSelectView`: PROJECT RAM or +Drive) opens on FUNC+LEFT when the two file systems differ, and on NO at the main list of a root; otherwise FUNC+LEFT and NO go up a folder. FUNC+RIGHT enters the highlighted row. Plain LEFT at the list does nothing; in the file menu it closes it. **[C]** the first study guessed plain LEFT.
- **[V] digikit today:** `dk_fw_menu_popout_ctor(obj, name, 0x40, 0, 1, 1)` (`runtime/platform/ui/src/menu.c:43`) builds every menu with `has_left = 0`, `has_right = 1`. A left panel needs the wrapper to pass `has_left` and a `left` callback (slot 42).

## View and component inventory

Cells: Y same, d differs, - absent. "digikit" is the state on branch feat/ds-layout. Marks follow the finding: items not named **[V]** above are **[D]** (read or inferred from string sites and vtables).

| kind | where used | keys | DT2 | DN2 | ST | digikit | address |
| --- | --- | --- | --- | --- | --- | --- | --- |
| side_panel_right | the three managers | RIGHT opens, NO closes | Y | Y | Y | part: `panel`, DK_UI_LIST | 0x40115f7a, slot 41 0x400b346a |
| side_panel_left | sound and kit managers, pickers | LEFT opens, RIGHT or NO closes | Y | Y | d (smaller) | none | slot 42 0x400b2bc2 |
| compact_list_checks | all popout views | UP/DOWN, YES, FUNC pages | Y | Y | Y | part: no check column | 0x40110970 |
| settings_list | about 25 menus | UP/DOWN, LEFT/RIGHT, YES, NO | Y | Y | d | has | 0x4011a234 |
| browser_sound | PRESET key, slot picker | key 7, NO | Y | Y | Y | none | 0x402073d0 |
| browser_kit | KIT MANAGER | pattern or kit menu | Y | Y | - | none | 0x401fdafc |
| browser_project | PROJECT MANAGER | SETTINGS > PROJECT | Y | Y | Y | none | 0x402035c8 |
| browser_sample | SRC page, slot assign | RIGHT file menu, FUNC+LEFT FS | Y | - | - | part: sample-picker design | 0x401f059c |
| filter_bank | sound and kit managers | left panel, TRIG 8..16, clicks | Y | Y | - | none | 0x400ae28a |
| filter_tags | sound and kit managers | left panel FILTER | Y | Y | Y (sounds) | none | 0x400b182c |
| tag_editor | right panel EDIT TAGS | arrows, YES, `<SAVE>`, NO | Y | Y | Y | none | 0x4010af2e |
| search_text | managers | left panel, FUNC+NO | Y | Y | d | none | 0x400b5fbe |
| sort_view_toggle | left panel | YES | Y | Y | d | none | 0x400b1310 |
| name_editor | rename, search, project name | UP/DOWN, YES, NO | Y | Y | Y | has | 0x40117ac2 |
| char_picker | FUNC in NameView | FUNC | Y | Y | Y | none | 0x401122ca |
| two_column_list | SongBrowserView | | Y | Y | Y | none | 0x40119b7c |
| icon_list_slots | SoundSlotListView, MachineListView | | Y | Y | Y | part | 0x400b9664, 0x4005efc6 |
| mod_dest_list | ModDestListView, grouped | | Y | Y | Y | none | 0x40104b18 |
| scale_view | ScaleMenuView, TrackNoteMenuView | | Y | Y | Y | none | 0x40080c62 |
| keyboard_view | KeyboardView | KEYBOARD key | Y | d (chord, arp) | Y | none | 0x4005dc58 |
| waveform_editor | ManualSliceEditorView | | Y | - | - | part: zoom | 0x4001cbba |
| sample_recorder | SamplerView | | Y | - | - | none | 0x40022c6e |
| step_grid | PatternGridView | | Y | Y | Y | none (LED only) | 0x40070c00 |
| pattern_select | PatternSelectView, PatternChainView | | Y | Y | Y | none | 0x400f8df6 |
| song_edit | SongEditView, SongSelect*, SongModePopup | | Y | Y | Y | none | 0x40083e10 |
| param_page_grid | ParameterPageView family | page keys | Y | Y | Y | has | 0x4006b0b0 |
| mixer_meters | none found (LED only) | | - | - | - | has: level, value_bar | |
| lfo_graph, env_graph | LfoPageView, AmpPageView | | Y | Y | Y | part, none | 0x4010ca20, 0x40073896 |
| mod_setup | ModSetupView | | Y | Y | Y | none | 0x40105a94 |
| stock windows | confirm, choice, message, toast, popup, progress, text | YES, NO | Y | Y | Y | has | finding 188 |
| large_confirm, text_window, blocker | | | Y | d | d | part | 0x4010fdcc |
| help_bubble, timeout, tap_tempo, assign_prompt | | | Y | Y | Y or - | none | |

Class tree: View -> CompactVerticalMenuView (0x40110624) and MenuWithPopoutSideBarsView (SoundManager, KitManager, ProjectManager; SoundBrowser and KitBrowser on top); DesignerVerticalMenuView (SampleManager, DT2 only); VerticalMenuView and VerticalSettingsMenuView (about 25 settings lists); TwoColumnMenu (SongBrowserView). There is no tab-bar class: pages are the page keys and paint-only dots. ST swaps in SoundMenuView, SoundSetupMenuView, GlobalParamsMenuView and PrePostRoutingMenuView, and adds TrigModifierPageView and RetrigSeqMenuView; DN2 adds MultiSourcePageView, VoiceMenuView, the chord and arp views.

## Backlog for the design system

P1, the DIGIKIT menu redesign:

1. `side_panel`: one component with a side flag; each side per instance; list x 2..0x7d with a left panel, left panel x 0..0x2b, right x 0x43..0x7f. Rules as above.
2. `check_list`: compact list with the check column (glyph 0x1b, 5 px left of the text), select all, clear.
3. `filter_panel`: SEL BANK style choice rows and FILTER as a checkable sub-list with `<CLEAR>`, pushed into the same panel (NO pops).
4. `filter_chip_header` (`SEARCH: "..."`, `FN+NO: CLEAR`): DT2 and DN2 only.
5. Wrapper change in `runtime/platform/ui`: `has_left` and a `left` callback in `dk_ui_menu_desc`.
6. `bank_overlay`: TRIG 8 = ALL, 9..16 = A..H, clicks 1..8, LEFT/RIGHT step -1..7.

P2: `tag_selector` (3 x 6, tri-state, `<SAVE>` at top and bottom, `<RESET>`, `<CLEAR>`, NO aborts; names given by the module), `tag_store` (32-bit mask per item id; no stock name source needed), `browser_list` (folders, `..`, RIGHT file menu, FUNC+LEFT for the file-system select), `search_header`, `two_column_list`, `icon_list`, `prompt_hint` bars.
P3: `waveform_view` with markers, `step_grid`, `char_picker`, `env_graph` and `lfo_graph`, `tab_strip`, `mod_matrix`, stock wrappers (large confirm, help bubble, timeout, assign prompt), `keyboard_roll`, `scale_picker`.

## Open items

- **[O]** ProjectManager per-instance panel flags: its slot 42 is the base stub, but the SETTINGS > PROJECT instance's flags were not decoded (0x400a5238, 0x401bbb2a, 0x401bbcb4, 0x401bbe68).
- **[O]** KitManager and ST slot 42 item lists; ST search.
- **[O]** Where the sound and kit libraries keep the mask (the `+0x580` test in slot 40).
- **[O]** Keys 23 and 24 (the bank hold flag +0x5a9) and bit 5 of the key event.
- **[O]** The label of the item between the 32 tags and NO TAG (string 0x40240da8).
- **[O]** Which six DT2 names the DN2 set replaces, and the ST list.
- **[O]** The check glyph 0x1b in the UI font; the paint of the grid and tri-state boxes was not re-derived by the second agent.
- **[O]** Paints of AmpPageView, LfoPageView, SongEditView and the waveform editor: sizes only.
