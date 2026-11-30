# XFADE: the stock SAMP on knob D (device-test build)

Status: device-test build (jrs/device-test). Needs a new firmware image (core/rows, core/dyndsp) and machines service: not on the device yet.

## Goal

XFADE's sample loading works exactly like the stock ONESHOT machine (DT2 OS 1.17 manual 9.7, 9.7.1, 13.6.1): a turn of knob D on the
SRC page opens the project's sample pool list, turning scrolls it, the track's [TRIG] previews the outlined sample, [YES] selects,
[NO] leaves, [FUNC] + [YES] goes to the +Drive (quick assign: preview, [YES] loads to the track and the pool), SAMP takes p-locks and
the LFO's Sample Slot destination works.

## Approach: the firmware's own SAMP

The stock list is not a parameter widget: `SourcePageView` opens it (DT2 1.17 `SourcePageView::vfunc_17` 0x400184ea, the encoder
event, and `vfunc_2` 0x400181fe, the keys) when the knob's parameter code (`vfunc_47`, slot 47 of the vtable) is one of the sample
slot codes 0xcd (SAMPLE / ONESHOT), 0xd6, 0xdf, 0xe8, 0xf1, 0xfb. A run-time machine's SRC page is a `SourcePageView` too, and the
machines service's code hook (`mf_code_hook` -> `dks_native_code`) answers `vfunc_47` with the code of a page's PARAM binding. So a
canvas page that binds D to the SAMPLE clone's code 0xcd gets the whole stock flow unchanged: list, scroll, preview, YES/NO,
+Drive, quick assign, p-locks and the LFO, and the stock SAMP widget on the overlay page.

What changed:

| Part | Change |
| --- | --- |
| SDK | `DK_PAGE_STOCK_SAMPLE` (3) for `dk_page_bind_stock` (`sdk/include/dk/page/page.h`): the clone machine's own stock parameter on the bound knob. |
| device profile, core/rows (image) | `[modules.knobs] sample = 0xcd` (devices/digitakt-ii.toml), written by `patchkit gen` as `PROFILE_SAMPLE_CODE` into `rows_info` word 61 (`P_SAMPLE_CODE`, an unused word). The stock machine rows are firmware tables outside `machines.rows`, so the service cannot read the SAMPLE row's knob 3 itself. |
| machines service | `lower` resolves `DK_PAGE_STOCK_SAMPLE` to the profile's sample code for the binding and writes it on that knob of the machine row (so the knob page, p-locks and the LFO destination list see SAMP there); a module parameter on that knob is refused, a page-row device (DN2) or a profile without the code refuses the binding. |
| core/dyndsp (image) | exports `_fw_sample_slots` (`dsp.voice.value.sample.slot_table`) and `_fw_sample_base` (`dsp.voice.value.sample.pool_base`) to run-time DSP objects. |
| jrs/xfade | D is the stock SAMP on both canvas pages (`src/stock_sample.h`); the SAMP parameter word, the module's SAMP list and the SDK picker are gone; H is the stock LEV. The DSP note-on reads the track's slot from the frame copy (knob 3, `value & 0x3ff`, p-locks and LFO applied by the firmware) and plays it from the stock slot table (`src/dsp/stock_sample.inc`). |

## Proof (DT2 1.17 emulator)

`modules/machine/jrs/xfade/tests/samp-list.device.test.ts`, XFADE on track 1 and the stock ONESHOT on track 2 with the same keys:
a turn of D opens the stock list and scrolls it (YES takes both tracks from OFF to slot 3); PUSH D, DOWN, DOWN, YES give byte-equal
list frames and the same slot (5) on both; NO leaves without selecting; the same on SRC page 2 (UP, YES: slot 4 on both); the note of
each track plays the same sample; FUNC + YES opens the stock ASSIGN SAMPLE browser, YES on a +Drive file loads it into the track's
slot and XFADE plays it (660 Hz); with the list open TRIG previews the outlined slot (220 Hz) and selects nothing; a SAMP p-lock on
step 1 (grid recording, TRIG held, D turned) plays the locked slot while a plain TRIG plays the track's. The other XFADE device tests
(playhead, stock TUNE, transport STOP / PLAY, PARA on the voice pool, mono base) set SAMP OFF and run on the module pool's entry 0.

## Differences from stock that remain

- Page 2's waveform: `dk_sample_stock_peaks` (device-test import, runtime 0.13.5, implemented by core/sample-pool on DT2) reads the
  file a stock slot's key names (key word 0, the file system id, through a read handle: finding 105) on the runtime's worker and folds
  it into 512 bins; the last two slots are kept and a new key reads again. Page 2 draws that overview; there is no detail window for a
  stock slot (a zoom stretches the overview), unlike the stock page. `tests/waveform.device.test.ts` holds the plot to ONESHOT's on the
  same slot.
- The LFO's Sample Slot destination is offered (the machine row has 0xcd on D) and the DSP reads the modulated frame value at each
  note, but no test drives an LFO onto SAMP yet.
- Fast turns of D: in a burst of encoder events 30 ms apart the stock list moved one row less on XFADE than on ONESHOT once (2 against
  3 rows in 13 events); the firmware's encoder scaling depends on the UI loop's timing, which the canvas overlay draw lengthens.
  Slow turns and the keys give identical results.
- SAMP OFF plays the module pool's entry 0 (the DSP rig's sample; empty on the device, so OFF is silent there as stock).
- The SAMP parameter word of the earlier XFADE (H, pool index) is gone: a project saved with it reads H as the stock LEV.

## Upstream

Upstream (main) has no `dk_page_bind_stock`, no clone-knob binding and no DSP export of the stock slot table; jrs/loop-machine keeps
the module pool, the module-drawn SAMP list and the picker. What upstream would need, smallest first:

1. `dk_page_bind_stock` (from eb559ce / 258b3f549) with `DK_PAGE_STOCK_SAMPLE`, resolved from a profile fact (`[modules.knobs] sample`,
   one more `rows_info` word); refused on page-row devices.
2. A device-neutral DSP contract for "the track's stock sample": an SDK include generated per device (the frame knob of the sample
   slot and the slot table's layout) and two `dyndsp_info` exports, or better a dsp-voice helper `_dv_stock_sample(track) -> record`
   so a module never reads firmware tables itself. Conflict: upstream's rule that a module sees no slot, pool or device address
   (`<dk/sample/pool.h>`). Upstream-acceptable alternative: the runtime mirrors the selected stock slot into the module's pool entry
   (the stock loader shares a block by key, finding 109), so the module keeps reading `dk_sample_pool_entry` records; p-locked slots
   would need the mirror per step, which is why the device-test build reads the stock table directly.
3. Page 2 waveform of a stock slot: a runtime import for the peaks of a stock slot (the stock key opens the file, finding 109), since
   the ColdFire cannot read the DSP's PCM.
