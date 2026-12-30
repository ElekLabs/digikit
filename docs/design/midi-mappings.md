# Mappings: the MIDI service, its screens and learn (design, 2026-12-29)

Status: replaced by [the midi service](midi-service.md), which says what is built; kept for the screens that are not. Static evidence only. Marks: V = read in the code, D = from a finding, I = inferred. It builds on [the seam](midi-seam.md); the order is in [the plan](../plans/extensible-architecture.md), PR 6c. Text entry is our own component, whose drawing the design system still has to make.

## 1. One screen, one module, one interface through the core
**Decision:** `digikit/mappings` replaces `digikit/shortcut-manager`. List, marks and learn go through the core: a new optional provider part `InputPart` (`kinds`, `mark`, `learn`, `learned`, `end_learn`), adopted by `shortcuts` and `midi`, served as `dk_bindings_list/learn/learned/learn_end` beside today's `dk_bindings_rebind/reset/stores`. Same pattern as `ParameterStore`.

**Why:** the first idea (one module over the services) does not hold in today's code. List and capture come from the service (`shortcuts_view.c:22-26,45-55` V), and a service call is a hard need (`module.toml:19` V). Only rebind, reset and stores are the core's (`module_calls.rs:24-62` V).
- Shared: `shortcut_page` (its `shortcut_effects` is already the seam, `shortcut_page.h:12-24` V), `page_lists`, `shortcuts_screen`, `save_refusal`, the workbench `Panel`, `read-pages`, `write-result`; the marks of `shortcuts/src/module_calls/entry.rs:8-19` become the part's.
- Stays: `key_text.c`; `chords/capture` in `shortcuts`.
- Rejected: two modules (two lists, against "one list for all"); one module importing both services (hard-needs both, two list shapes).
- Changes it: the part moves SVC_ABI. If it cannot ride an ABI step, use a shared crate and two effect tables in the module.

## 2. Screens (32 columns of 4 px, 8 rows of 8 px: findings 206 D, `shortcuts_screen.c:52-70` V)
List. `title_bar`, `column_row` with mark column, `scrollbar`, `hint_strip`, `dk_focus` list. UP/DOWN, YES opens, NO closes, FUNC+NO deletes or resets.
```
            MAPPINGS            
T1 CUTOFF           + CC74 CH1 #
T1 DECAY            + CC75 CH1 #
FX DELAY TIME       * N1:20 C1 |
MANTRA PAGE           TRK+PAGE |
SHOT START T4       ! CC20 CH2 |
MANTRA RANDOM       + NOTE C3  |
[<]FILTER  [YES]EDIT  [>]LEARN  
```
- LEFT: `side_panel` + `check_list` (KEYS, CC, NRPN, NOTE). RIGHT: `side_panel` (LEARN, MAP ACTION, RENAME, DELETE). **Missing:** the C verbs of the panel for modules (`design-system.md:655,742` V).
- MAP ACTION: the same list component over the core's `actions`; YES picks.
- Empty: `          NO MAPPINGS           ` centred, hint `[>]LEARN`.
- Module not loaded: row `PLUCK DECAY T2      - CC21 CH1 |`, hint `MODULE NOT LOADED  [FUNC+NO]DEL `. **Missing:** the list walks live modules only (`binding_list.rs:84` V).
- Full: hint `NOT SAVED: FULL (64)`.

One mapping. Same components; LEFT/RIGHT change a value, YES on SOURCE learns again, YES on NAME renames.
```
           T1 CUTOFF            
SOURCE                   CC 74 |
CHANNEL                      1 |
FROM                         0 |
TO                         127 |
SAVED IN                DEVICE |
NAME                 T1 CUTOFF |
[YES]CHANGE     [FUNC+NO]DELETE 
```
Learn. A display overlay (`DK_UI_VIEW_OVERLAY`, exists) with `hint_strip`; the stock page stays in use.
```
................................
................................
................................
................................
................................
................................
................................
LEARN: TURN A KNOB      [NO]END 
```
Next strips: `T1 CUTOFF: MOVE A CONTROLLER    `, then `T1 CUTOFF = CC74 CH1    SAVED   `. Clash, no question (ui-rules rule 5): `CC74 WAS FILTER FREQ: YOURS WINS`. The key clash still uses the firmware confirm (`shortcuts_view.c:40-43` V); the catalogue has `DialogResult` but **no drawn dialog**.

Rename. Our `TextField` (`text_field.rs:4-14` V: UP/DOWN character, LEFT/RIGHT caret, YES done, NO cancels, FUNC+NO deletes, FUNC picker). **Drawing missing** (design-system session). Large font, 15 characters fit; geometry not measured here.
```
              NAME              

       T 1   C U T O F F        
       ^
```

## 3. Workbench page
`SettingsGroup` per source kind, `SettingsList`, `MappingRow` (from `ActionRow`), `EditForm` with `Select` (kind, channel, scope), `TextInput` (number, name), `Slider` (from, to), `Button`, `ErrorLine`, `StatusChip` for marks. Protocol `Mappings`, served by the module as today: `List(first, kinds)`, `Keys`, `Targets(first)` (knobs and actions), `Check`, `Save` (whole mapping, idempotent), `Delete`, `Reset`.

## 4. The `midi` service
- **Owners:** `Midi` (shell, `Tick`, `InputPart`); `MidiBindings` (`refresh` on revision); `MatchTable` (`publish`, `find`); `Received` (`put`, `drain`: latest value and dirty bit per mapping, as stock's cache); `NrpnAssembly` (`feed`); `Learn`; `StockNumbers` (`holder_of`, through the stock lookup, finding 239 §2 D). One file each in `services/midi/src/` with `<noun>/tests.rs`; `dks/src/{lib,hooks,firmware}.rs`. No module call of its own.
- **Tasks:** MIDI task: `feed`, `find`, `put`. UI tick: `refresh`, `publish` (one word swap), `drain` to `dk_param_receive` or `CoreApi::fire`, `Learn::tick`.
- **Hook:** DT2 CC handler 0x4011f5c4, no callers, unique hash (V, fw dossier), reached through status table 0x4021e67c entry 11 (239 §4 D). A `[[patch]]` of that 4-byte word (`ports/fw/README.md:59-61` V; precedent, the knob word, `design-system.md:449-454` V): atomic, restored at stop. An asm shim calls a Rust leaf that never blocks or enters the owner. Not mapped: `jmp` stock. Mapped: `rts`, so the firmware never sees it.
- **Safety (I):** MIDI task p7, UI p6 (239:53 D), so the UI runs only while p7 is blocked, and p7 cannot block in a leaf. The park gate (`park.rs:1-7` V, tasks below the UI) is not needed. One task serves three queues (0x4011f08e V), and core/platform already hooks it (`ports/fw/midi.toml:45-53` V).
- **Probe first:** a fixture service patches the word with a counting leaf; CC on DIN and USB during 200 loads and reloads. Pass: every CC reaches stock, the word is stock after unload, no fault. Before it, a refscan of the table.
- **Learn:** OFF, ARMED, HAS_TARGET (old value put back), saved, ARMED. Out: NO (a `key_subscribers` row held while learning); idle timeout; the starter module leaves; service stop (hooks restored first); project load (revision moves, nothing written); power-off (nothing pending).
- Changes it: another reader of the table or a blocking call before dispatch means the gate must first cover the task.

## 5. Tests
- Unit: `services/midi/src/<noun>/tests.rs`; `tests/learn.rs` (every way out), `tests/hooks.rs`.
- Contract: `tests/contract.rs`, plus input cases that the suite runs for any service with `InputPart` (paging, marks, learn idempotent, ends on detach, full by name), so `shortcuts` gets them too.
- Module: `modules/tool/digikit/mappings/tests/logic.hostc.test.ts`, stories `sdk/stories/scenarios/mappings.c`, workbench tests over `packages/module-ui/testing`.
- Assembly: `assembly_tests/input_part.rs` (one fit, one refusal); the word patch in `patch_assembly_tests.rs`.
- Device, `services/midi/tests/device/`: `midi-learn` (plan 6c.8) and `midi-reload` (the probe kept).

## 6. Steps (bytes are estimates; measure each)
0. Probe and finding. 0 B.
1. `InputPart`, `shortcuts` on it, the manager through the core. Core about +0.8 KB.
2. `mappings` with keys only, workbench page. About +1.5 KB.
3. `midi`: CC to knobs, made in the workbench, emulator sender. About 6-8 KB, 1 KB bss.
4. Learn and overlay. About +3.5 KB.
5. NRPN, notes, actions.
6. Rename, after the text entry drawing.

Order: 0 before 3; 1 with groundwork's ABI step; 6 last.

**Conflicts**
- site-relay.md:182 (Em, 2026-12-07) bars MIDI-task sites; item 4 narrows it.
- The seam says a missing module's mappings are unseen; plan 4.4 says shown.
- 64 names of 15 characters roughly double the seam's 0.9 KB.

**To decide**
1. Allow the leaf word patch in the MIDI task after the probe? Recommend yes.
2. What brings `midi` up, since a service runs only while a module needs it? Recommend `mappings` needs both.
3. Module id and menu name. Recommend `digikit/mappings`, MAPPINGS.
4. Learn idle timeout. Recommend 30 s, because learn puts every knob turn back.
5. Key clash and "where to save" follow MIDI (no question, DEVICE default)? Recommend yes.
6. Refuse CC 6, 38, 96-101, 120-127 as sources? Recommend yes.
7. Missing module: shown or unseen?
8. Sizes above 1 KB.

**Not found**
- Groundwork's real row and where a stock knob's mapping is saved: that lane.
- DN2 and Syntakt handler and table (no DN2 database here), other readers of the table: scout.
- `key_subscribers` row count; an optional service need (`dkheader/needs.rs`): scout.
- Whether an overlay can take NO without a flash; stock editor geometry: design-system session.
