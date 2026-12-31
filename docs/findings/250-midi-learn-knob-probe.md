# MIDI learn: which knob, its name, and the NO LED (DT2 1.17, DN2 1.12, Syntakt 1.42)

Marks: **[D]** measured or read once, **[O]** open. Emulator only, DSP mode `link`, one run each; no hardware. Probe code is not committed (a commit hook refuses its raw firmware addresses): it is in the worktree `lanes/learn-probe` (`services/midi/dks/src/learn.rs`).

## Result

- **A push of a data knob can be taken in the key walk of `core/input`, and it shows the knob without any stock effect. [D]** The page is found on the view stack. This reaches stock and module knobs.
- **A turn hook at page-view slot 22 sees stock knobs only. [D]** `machines` takes the turns of its module knobs first (SHOT: `set_value` with no slot 22 call).
- The page's vtable slot 47 gives the code, `cf.page.fn.view_track` the track, and `dk_param_next` with `parameter_code` the `dk_param_id`.
- One `led_pulse` lights NO once and leaves the LED to the firmware afterwards. **[D]** Which LED is NO on the Syntakt is **[O]**.

## What a push does in stock **[D]**

On DT2 a push of ENC A to H reaches the page's key handler (`ParameterPageView::vfunc_2`, DT2 0x4006cf20, DN2 0x4006787c, Syntakt 0x4003bc74) as key ids 0x29 to 0x30 (Syntakt 0x28 to 0x2f). It changes no value on the pages tried, but:

- while held, the page shows the knob's value (read from the handler's code and seen on the screens);
- a tap opens a list on list knobs: SAMPLE and LFO DEST on DT2;
- on SHOT, `machines` opens the sample list on a click of SMP;
- what a push does on a MIDI track was not checked **[O]**.

## PRESS: claimed in the key walk **[D]**

A second subscriber in `key_subscribers` answered 1 for the encoder key ids while a test word was set.

- No list opened (SAMPLE, DEST, SHOT SMP), no value was shown, `set_value` was not called, and the page's key handler was not reached (press, repeats and release).
- The held state stays: a turn during the claimed push was still coarse (slot 22 delta -0x1000 on DT2) and **did change the value**. After the release a turn had its normal step.
- With the word cleared, a push was stock again (SHOT SMP and SAMPLE lists opened).
- A service takes its row in `start_in` only (a later call answered -19).

A hook at the page's key handler instead (no stack walk) also gives the view and the knob, and a menu on top refuses by itself, but it is too late: the DT2 SRC page opens the SAMPLE list before it calls the base handler, and SHOT's SMP list still opens.

## The page on the stack **[D]**

`dk_debug_top_view` does not give the page: the top of the stack is a hidden view at rest. The page is the first view from the top whose vtable slot 22 is the turn function. Views above it at rest: **5 on DT2, 4 on DN2 and the Syntakt**. SETTINGS adds one; so does a destination list. The probe used "at most 5", which accepted a push under SETTINGS on the Syntakt. A product needs the exact set of resting views of each device (their classes), from device data, or an answer from `core/ui` **[O]**. Resting classes on DT2: HelpBubbleView, KeyboardView, a pattern grid or sound slot list view, TempoLedView, SamplerLedView.

## From knob N to the mapping **[D]**

1. `track = cf.page.fn.view_track(view + 0x74)`. Check the number first: on the Syntakt tracks 9 and 12 were refused here, with no further call into the firmware.
2. `code = view->vtable[47](view, N)`. 0 means no parameter there.
3. A code with no stock row (from 275 on DT2) is a module row. A `dk_param_next` loop that compares `parameter_code(id, track)` gave the right module and item for SHOT TUNE, PLAY, SMP, START, END.
4. `parameter_set(code, track)` of the `midi` service answers `E_UNMAPPABLE` for the Trig and MIDI sets.

The title of the page is in the page descriptor: `page = (*(view + 0x7c))[*(view + 0x90)]`, then `cf.page.fn.page_desc(page)` (name, title, 9 codes; 0x2c bytes). The Syntakt has no port rule for that function (0x4007ba48, table 0x41ba03c8).

| Place | Result (PRESS) |
| --- | --- |
| SRC, FLTR, AMP, FX, LFO; global FX (DT2); mixer (DT2) | stock code **[D]** |
| SHOT on track 2 (stock knobs on tracks 1 and 8) | module `dk_param_id` **[D]** |
| Ascend's send knob (FX page 2/2, code 0x14b) | no stock row and no `dk_param_id`: cannot be mapped with today's records **[D]** |
| pages of an fx module's own | not reached **[O]** |
| TRIG | unmappable (Syntakt knobs G, H are sound values and are mappable) **[D]** |
| MIDI track (DT2) | unmappable **[D]** |
| SETTINGS menu | refused on DT2; the probe's rule let it pass on the Syntakt; DN2 not run |
| popup | a list on top adds a view and is refused by the count; other popups not run **[O]** |
| Syntakt tracks 9 and 12 | refused by the number **[D]**; 10 and 11 not run |

**Trap:** on the mixer and the global FX pages `view_track` gives the selected track, and the code belongs to the FX set. A record for `Set::Fx` must take `TrackLimits::fx_track`. The probe did not do this.

## TURN: slot 22 **[D]**

DT2 0x400696da, DN2 0x40063fd6, Syntakt 0x40037f9a: `(view, code, delta, ...)`. Turns of stock knobs arrived on all three (SRC or SYN, FLTR; FX or LFO; TRIG and mixer on DT2). It is called only when the encoder filter lets a step through, so the knob must be turned some counts. SHOT's knobs (also on a second SHOT track) did not arrive. Under an open destination list the page's knobs still arrived. Module knobs on DN2 and the Syntakt were not run; the hook of `machines` is the same there. MIDI track values that are off did not arrive. The hook that returns without the call was not built **[O]**.

## Names **[D]**

The stock row has the long name at +0x28, the owner name at +0x2c and the short name at +0x30 on all three devices (60-byte rows on DT2 and DN2, 52 on the Syntakt). All 275, 321 and 505 rows gave readable strings. Tables: 0x4020f59c, 0x401f83a4, 0x4022d83c. The page title is from the descriptor above; on a SRC page it is "Source" or "Synth", not the machine's name.

| DT2 code: long / short / owner | DN2 | Syntakt |
| --- | --- | --- |
| ca Tune / TUNE / Sample | dc A Delay / ADEL / SYN | 9e Tune / TUNE / BDMD |
| cb Play Mode / PLAY / Sample | dd A Trig / ATRG / SYN | a1 Pitch Sweep / SWEP / BDMD |
| ce Start / STRT / Sample | e2 Phase Reset / PHRT / SYN | a5 Decay / DEC / BDMD |
| 24 Frequency / FREQ / Filter | 24 Frequency / FREQ / Filter | 3a Frequency / FREQ / Filter |
| 2d Attack Time / ATK / Filter | 2d Attack Time / ATK / Filter | 40 Attack Time / ATK / Filter |
| 3e Attack Time / ATK / Amp | 3e Attack Time / ATK / Amp | 49 Attack Time / ATK / Amp |
| 4b Speed / SPD / LFO1 | 4b Speed / SPD / LFO1 | 56 Speed / SPD / LFO1 |
| 4e Destination / DEST / LFO1 | 4e Destination / DEST / LFO1 | 59 Destination / DEST / LFO1 |
| 44 Delay Send / DEL / FX | 44 Delay Send / DEL / FX | 4e Delay Send / DEL / Amp |
| 71 Delay Time / TIME / Delay | 12d Bit Reduction / BR / FX | be Tune / TUNE / SYTN |
| 96 Threshold / THR / Master | 131 OVR Routing / OD.RT / FX | 15 Trig Note / NOTE / (none) |
| ff Bit Reduction / BR / FX | 14 Trig Note / NOTE / (none) | 22 Portamento Time / PTIM / Portamento |

## The NO LED **[D]**

`led_pulse(id, ticks, value)`: DT2 0x40133e58, DN2 0x40132240, Syntakt 0x40113c58, called from the UI task (the claimed push).

- DT2 and DN2, id 14: only LED index 13 changed, to the value given, for about 8 ms a tick (ticks 100: about 830 ms), then it was as before. With SETTINGS opened during the pulse the pulse stayed to its end, then the screen's own LEDs showed. On DT2 a pulse on a lit LED (id 12) showed the pulse value, then the stock value again. A stock state that lights NO itself was not found on the pages tried **[O]**.
- Syntakt: id 40 changed LED index 39 only (value 0x0a read 0x21; 0x14 read 0x71), about 11 ms a tick; a pulse on the lit index 19 returned to 0x71. That index 39 is NO comes from the table of [251](251-view-led-claim.md) and is not seen on a panel **[O]**.
- Syntakt safety, read before the call: the function takes a mutex, writes the LED tables in RAM and sends 2 or 3 bytes through the eDMA channel 35 ring whose destination is 0xec07000c, UART8 data (set up at 0x40002782). UART8 is the panel MCU's line ([58](58-panel-input-path.md), for DT2 and DN2; the Syntakt setup is the same kind). Its callees are the mutex calls, that send and the LED state writer (0x40113be4 to 0x40113b10 to 0x40113ac4, which sends the same way). Nothing of the analog side or the FPGA is touched.

## Size **[D]**

The `midi` service object with the probe: text 9,112 bytes against 7,678, data 320 against 218. This holds both entry points (walk and page hook), the record words and the LED call, so it is more than a product needs.

## Not reached

Hardware; fx module pages; DN2 module knobs; a turn hook that does not call; popups other than lists; the Syntakt's FX pages; MIDI tracks on DN2 and the Syntakt.
