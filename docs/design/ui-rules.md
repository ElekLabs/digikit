# UI rules for digikit lists and browsers

Status: accepted by Em (2026-11-02).

## Rules

These rules apply to every list, browser and menu that a module or the runtime opens.

1. YES on the final item (a file) does the action and returns to where the flow started. The whole flow closes (all levels) and the user is back on the page they came from. YES on a slot that holds something to select is final too: it selects the slot and the flow closes. YES on any other slot is not final: it opens the browser for that slot.
2. NO goes back one level and changes nothing.
3. RIGHT opens the side panel for extra actions (for example CLEAR, INFO). LEFT or NO closes the panel.
4. When a list opens, the current choice is marked and the cursor starts on it.
5. No confirm dialogs in a flow. An error shows where the user looks next (the row, or the page), not in a dialog (one-button flows).
6. Use the firmware font and stock views (core/ui `DK_UI_LIST`, `DK_UI_TEXT_PAGE`).
7. Texts are Simplified Technical English and as short as they can be while they are still clear: say what is, or what to do. One word for one thing on every screen, the stock word where there is one. No jargon, slang or comments. Example: REPLACES FILTER FREQ, not ALSO ON FILTER FREQ, THIS ONE WINS.
8. In a list, LEFT opens the side panel that narrows the list (sort, filter, one module, one track); RIGHT opens the side panel with the actions (rule 3). A list too short to narrow has no panel on the left. In a list, FUNC + UP or DOWN moves a screen and nothing else (text entry uses these keys for its characters, as stock does).

Stock reference: the Digitakt II pool list (manual 9.7). YES selects the sample and closes. Loading a file from the SAMPLES browser assigns it to the track.

## The chooser component (SDK)

A reusable list-and-browse component built on the chooser view of the system package (`<dk/ui/controls/chooser_view.h>`). It is generalised from the sample picker (sdk/src/sample/picker.c, and the rules and texts of the system package, runtime/apps/ui-components/src/row_sort.c and sample_text.c).

- Slot-list mode (`<dk/chooser/chooser.h>`): a list of numbered slots with a title, one row per slot (an empty slot has a row too, for example `-`), a marked current slot, an optional side panel per slot, and a browser level (folder browser on the SDK file listing).
- YES on a slot that `selectable(ctx, slot)` names selects it: `done(ctx, slot)` runs and the flow closes, `fill` is not called. YES on any other slot opens the browser for that slot. YES on a file calls `fill(ctx, slot, path)`: the module loads the file into that slot (a filled slot is replaced) and returns the slot, or a negative error.
- The browser for a slot whose `start(ctx, slot)` gives a path opens in that file's folder; until the first listing is complete the browser shows only its `..` row; then the cursor goes to the file by name (it stays on the first row when the file is not listed, and when it lies past the 128 rows kept). A folder that is gone gives the nearest folder above it that lists, at last the root. A side-panel action opens the same browser with `dk_chooser_browse(slot)` (for example REPLACE).
- Result callback: `done(ctx, slot)` is called once after `fill` succeeded. It is not called on NO or on an error.
- "YES closes the flow": after `fill`, the chooser closes all its levels in one step, then runs `done`.
- NO in the browser goes up one folder, and out of the browser at the root, back to the slot list with the cursor on the same slot. NO in the slot list closes the flow. RIGHT on a slot opens the side panel (`panel` callback).
- An error from `fill` closes the flow and shows its text in a message on the page; `done` is not called.
- The list shows a load as it goes: the view pulls the rows at every frame, with no refresh and no timer.

Users: SHOT's SMP slot list now. Later, any module with slots that files are loaded into, and the DIGIKIT > MODULES view after a separate review against these rules.

## SHOT: SMP pool flow

SHOT page (DT2: A TUNE, B SMP, C START, D reserved, E END, F REV, G PITCH, H LEV; DN2: B SMP, C START, E END, F REV, G PITCH; A, D, H free):

```text
DT2 (SRC page)                          DN2 (SYN page)
+-----------------------------+         +-----------------------------+
| TUNE   SMP   START   --     |         |  --    SMP   START   --     |
|  0     00     0             |         |        00     0             |
| END    REV   PITCH   LEV    |         | END    REV   PITCH   --     |
| 127    0     64      100    |         | 127    0     64             |
+-----------------------------+         +-----------------------------+
 D = reserved (stock sample slot)        A, D, H free for DN2-only parameters
```

v1 shows the slot number on SMP; the pool list shows names. The name on the knob needs a value-text hook (later step).

Slot list:

```text
+------------------------+
| SAMPLES                |
| > 00 KICK        0.4s  |   (> = the slot SMP points at, cursor starts here)
|   01 SNARE       0.3s  |
|   02 -                 |   (empty slot: YES loads a file into it)
|   ...                  |
|   15 -                 |
+------------------------+
```

Browser (opened for the slot the cursor was on):

```text
+------------------------+
| SAMPLES                |
|   .. /                 |
|   DRUMS /              |
|   kick_01.wav    35 KB |
|   snare_02.wav   28 KB |
+------------------------+
```

Flow:

```text
click SMP (release without a turn) -> slot list 00..15, cursor on the current slot
  YES on a slot     -> a slot with a sample (queued, loading or ready): SELECT it, SMP = that slot, back on the page, nothing loads
                       an empty slot or an error slot: file browser, to load a sample into THAT slot (on a file that the slot holds: its folder, the cursor on it)
    YES on a file   -> loaded into that slot, SMP = that slot; back on the page (one press, the whole flow closes)
    error           -> back on the page; the error shows as a toast (e.g. PATH TOO LONG OR BAD)
    NO              -> back one folder; at the root back to the slot list
  NO                -> back to the page; nothing changed
  RIGHT on a slot   -> REPLACE / CLEAR / INFO (an empty slot: CLEAR / INFO); REPLACE opens the file browser for that slot
turn SMP           -> chooses between the loaded slots (p-lockable), as before
```

## Runtime API for parameter-driven flows

- The click callback gets the track of the page and the value the page shows for the clicked knob ([machine page click](machine-page-click.md)).
- A list it opened sets the value with `dk_param_turn`, by the ids of the module and the parameter; the rules are in [parameter access](parameter-access.md). While TRK, FUNC or PAGE is held it refuses. A held step key is not refused: the picker is a full-screen view that stops the TRIG press, so the sequencer never sees it.

## Open questions

1. MODULES view (our own since 2026-12-24): review against these rules as a separate step (recommend yes, after SHOT).
2. Show the sample name on the SMP knob (value-text hook): later step.
