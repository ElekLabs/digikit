# Commands of a view: keys, lights and hints from one list (design, 2026-12-29)

Status: proposed, no code. A view declares once what its keys do and when; key handling, the exclusion from shortcuts, the lit key and later the text of a hint follow from that list. The first user is MIDI learn (NO is lit while learn is on). It extends sections 15 to 17 of [the design system](design-system.md).

**Result of the probe (2026-12-29, emulator; finding 247 in lane led-probe).** The claim works on DT2 and DN2: only NO is lit, the keys of a stock menu stay as stock, the light is off within a frame of the close and after an unload. Three things differ from this design. (1) The view may claim only while it is the TOP view; else NO stays lit under a stock menu. (2) A fault in `can` is not contained: the device stops with the key lit. (3) It costs about 900 flashed bytes, not 300 to 450, and about 550 instructions in each LED frame. On the Syntakt the mechanism works, but an LED of the NO key is not proven. Proposed: learn starts with the timed light of the firmware (`led_pulse`), called from the card by the part that owns learn, only while no other view is on top; no flash. The pattern below is built when it has a second user, best after `core/ui` has moved to the card.

**Rules added in the check against the design system (2026-12-29); they win over the text below.**

1. **Order:** a modal component (a confirm that is open), then the view's own commands that are possible now, then the focused component, then `key_default`. An own command on a chord that the focused component uses must have a `can`; the pool refuses it otherwise and logs it, with a contract case. A release goes to whoever took the press, also when `can` changed in between.
2. **Not possible now:** on a page the key goes on to the component and then to `key_default`, and the page still keeps the chord from shortcuts. On an overlay the key goes on to the screen below, and the overlay keeps nothing: it takes only what it can do now.
3. **`part` says how a key arrives,** not the value of `id`: FOCUS commands arrive as keys; VIEW commands need an `id`, and 0 is refused.
4. **The light** goes through the view's own claim, as stock's prompt does it. The probe must show: every other `dynamic_cast` of the firmware on our view answers as today; the type data is constant and shared by all views; `can` runs under the fault guard of the view's draw; close, unload and a fault while the key is lit leave nothing behind; the LED ids of the device data hold on the current OS versions. If it fails, `led_pulse` serves for this one light, and only while our view is the top one that may claim.

**Rules added in the check against the shortcut matcher (2026-12-29); they win too.**

5. **A command runs on the tap, not on the press.** The view that owns the chord takes the press; the command runs when the key is released as a tap. A press that became a chord runs nothing: NO + TRIG (solo) while learn is on does not end learn, and a combination with NO as the held key can be recorded. Contract case: NO held, TRIG pressed, NO released: no command; the same while recording.
6. **The pool answers, the matcher does not read the list.** `ui_scope_info` version 2 asks: does the view on top keep this key with these flags? The pool answers with overlays, a modal component, `can` and the fault guard in one place. No service knows the layout of `dk_command`. Overlays, which the matcher does not see today, are covered by this. The order of page and global shortcuts stays in `precedence.rs`.
7. **It needs a flash,** because `core/ui` is resident (view pool, overlay dispatch, light, `ui_scope_info`; 300 to 450 bytes, estimated). It goes into the next flash that is due anyway, as a PATCH: `dk_ui_view_set_commands` is added, `dk_ui_view_set_chords` stays as a thin call that fills the same list, marked as deprecated, and modules that are packed already go on working. The old call leaves with the next MINOR, together with `dk_ui_settings_row` and the resident `service_query` and `service_command`. The new shortcuts service still works on a core that is not flashed yet: it reads version 1 of `ui_scope_info` too, or it is refused at load with a clear reason. Once `core/ui` has moved into the system package ([plan](../plans/ui-in-system-package.md)), changes like this need no flash.
8. **Not covered on purpose:** a view that takes every key for a while (the shortcut manager while it records) is a modal state of the view and keeps its own code.

Static reading only; nothing was run.

**What the firmware does**
- The LED frame does not ask our views today. The walker (DT2 0x4011bd1e) does `dynamic_cast<LedHandler>` on each view and calls slot 2. Our view is a plain `View` with a copied vtable (`runtime/platform/ui/src/module_views.c:28-31,75-89`).
- Stock AssignPrompt is View plus LedHandler at +0x4c. Its method (DT2 0x40019330) calls `setter(mgr, 0xe, 2, 0x71)` for NO and claims YES off (0xd, layer 1).
- Ids are in data: `devices/digitakt-ii-leds.toml:134-139` has NO `led = 13`, which is firmware id minus 1 (line 5). The header still says OS 1.16.
- Syntakt: 28 is NO's key code, not an LED id. `devices/syntakt-leds.toml:200-203` has `seen = "none"` and no LED.

**1. Toolkits**
- Cocoa asks the responder "is this item valid" when it needs to (`validateUserInterfaceItem`); Qt stores `enabled` on the action, which is the second copy we want to avoid.
- VS Code and Emacs resolve keys by nested scopes in one matcher. Games draw the button prompt bar from the active action map.
- The fit here is the Cocoa pull with the game prompt bar, where the lit key replaces the glyph. Stock already does this per view through LedHandler.

**2. Design**
- **Owner:** `CommandList` of a view, in the view pool. It replaces `ChordList` (`runtime/platform/ui/views/src/chord_list.rs`). The pure rules (match, "lit now") go in `packages/dkcontrols`; the pool applies the effects.
- **Record:** `dk_command` is the five words of `dk_chord`, then `id`, `label`, `flags` (HINT) and `can` (NULL means always).
- **Call:** `dk_ui_view_set_commands(view, part, list, count, modal)` replaces `dk_ui_view_set_chords`. `part` is VIEW (the module's own) or FOCUS (pushed by `dk_focus`, as chords are today). Both are kept by pointer.
- **Delivery:** `id` 0 means the key reaches `input` as a key (components; the walk test binds list to behaviour as now). Any other `id` means the pool takes the press and `input` gets `DK_INPUT_COMMAND` with that id.

```c
/* learn: a display overlay */
static const dk_command learn[] = {{.chord = {DK_INPUT_KEY, DK_KEY_NO}, .id = END, .label = "END", .flags = DK_COMMAND_HINT}};
dk_ui_view_set_commands(view, DK_COMMANDS_VIEW, learn, 1, 0);
/* a list: own commands beside the focus list */
{.chord = {DK_INPUT_KEY, DK_KEY_NO}, .id = CANCEL, .label = "CANCEL", .flags = DK_COMMAND_HINT, .can = capturing},
{.chord = {DK_INPUT_KEY, DK_KEY_NO, 0, DK_INPUT_FLAG_FUNC}, .id = RESET, .label = "RESET", .can = row_changed},
/* a dialog: nothing; the confirm component pushes its own list, modal */
```

- **Who asks "possible now":** the pool calls `can(arg)` at a matching press and in each LED frame, for HINT commands only. The frame is in the UI task (finding 205 §5c). Nothing is stored.
- **Not possible:** the command still owns its chord, so no shortcut fires under it; it does not run and has no light.
- **Order:** own commands that are possible, then the focused component, then `key_default`. This is what `shortcut_page_key` already does by hand, but it changes the wording of design-system §16.
- **LED:** our view gets a LedHandler part and its own type info. Slot 2 writes `setter(id, 2, value)` per lit command, with id and value from device data.
- **Overlay:** an overlay with commands takes only those chords (`key.rs:25` passes all today). This is §15's planned "interactive overlay".
- **Close, unload, crash:** claims last one frame and the firmware clears them (0x4003098e, 0x400309b6). Nothing to restore.
- **Stock view on top, two views:** the walker and the key walker both go top-down and the first claim wins, so light and key agree.
- **Nested focus:** unchanged; precedence stays in `services/shortcuts/src/chords/precedence.rs`.
- **Hint rule:** a light only for a single key that acts in a mode. Never list or dialog navigation, never FUNC combinations. Steady, stock value.

**Requirements of the design-system owner**
- One list as the only source: met for module commands. Components keep code checked against the list by the walk test.
- Replaces `set_chords`: met; the old import is removed in the same PR.
- "Possible now" asked, not stored: met.
- LED through the frame claim: met in design; needs the probe.
- Components declare the same way: `CHORDS` becomes `COMMANDS` in dkcontrols.

**3. What it replaces**
- `dk_chord` and `set_chords` (`sdk/include/dk/platform/ui.h:167-185`), `ChordSink`, and the 20-byte stride in `precedence.rs:21`.
- Shortcut manager: `shortcut_page.c:223` and `:233` (handlers) and `:348` ("NO CANCELS").
- Track manager: `manager_view.c:79-94` tests each key twice and declares no chords, so shortcuts are not excluded.
- Learn: the planned `key_subscribers` row and the "[NO]END" text.
- Moves: learn now; shortcut manager when it becomes mappings; track manager only when touched. The menu, chooser and mantra get the rename only, which is not worth more.

**4. First step**
- Probe first, half a day, no product code: a view with a LedHandler part on DT2 and DN2, read with `leds.get`.
- Then one PR of about two days: record, call, overlay dispatch, LED claim, dkcontrols rename, shortcuts stride.
- Bytes are estimates to measure: about 300-450 flashed, 12 heap per view, 36 per command.
- ABI: one import replaced, one event kind, `ui_scope_info` version 2, five anchors per device, a key-to-LED table generated from `devices/*-leds.toml`.
- Missing LED: no light and one log line; the hand text stays in this step.
- Confidence: medium on the probe, high on the rest.

**5. Foot guns and tests**
- Removed: handler, hint, light and exclusion disagreeing; undeclared module keys; a light left on.
- Brought: `can` runs module code at 30 Hz; type info built by us on a firmware object; an own chord shadows a component's.
- Unit: contract cases in the views host tests and dkcontrols. Stories: a learn key script with the lit keys beside each frame. Device: one test on `ui-views` (NO lit, command arrives, off on close).

**6. Not now**
Derived hint text and key names in the package (second use: mappings), menu-panel rows, off-claims over lower views, blink or colours, an LED call for modules, rebinding of view commands.

**Conflicts and order**
- `midi-mappings.md` §4 (NO through a service key row) conflicts with the overlay command.
- The view pool and the matcher belong to the shortcuts session.
- Order: probe, the core/ui PR, then learn (midi step 4), then mappings screens with derived text.
- If the probe fails on a device: `led_pulse` re-armed each UI pass with a short count, so it ends by itself.

## To decide
1. **Where NO lives in learn.** (a) On the learn overlay: key and light follow the screen stack, so a stock menu opened during learn gets NO first and the light goes off. (b) On the service: NO always ends learn, and the light must go past the claims. I recommend (a).
2. **Text beside the light.** Keep "[NO]END" on every device in the first step, then show text only where the key has no light once text comes from the list. I recommend this. The other option is to drop the text on DT2 and DN2 now.
3. **Which keys get a light.** One key, acting in a mode, steady stock white; never navigation. I recommend this rule, with dialogs doing what stock does.
