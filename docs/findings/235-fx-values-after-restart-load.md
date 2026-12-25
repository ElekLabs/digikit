# Module fx values after a restart and a project load (DT2 1.17)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open.

Symptom: save a project with a loadable fx module, restart, load it: machines and stock fx values return, the module fx values are the module's defaults. Without a restart they return.

## Measured **[D]** (emulator, DT2, write watch on the live kit's mark halfword, the fx ID row and the live kit pointer)

- The live kit is project kit 0, `0x426532b8` (= project object `0x41776c9c` + `0xedc61c`; the project loader `0x400df95a` loads 128 kits there with `0x400db898` at `0x400dfacc`, kit stride `0x5574`). `cf.sequencer.value.kit_ptr` (`0x43165028`) is written only with that pointer (`0x400d75ae`, in `0x400d756e`) through the whole flow. The 129th `0x400db898` call fills the scratch kit `0x428fecb8` (the value of `fxp_last_load`).
- The stock fx array loader `0x400daf54` (called by `0x400db898` for each kit) does not write the halfwords the effect rows use.
- After the restart, before the load: the fx service has placed the effect (IDs row `[38617,0,0,0]`) and seeded defaults and the mark (`0x46a7`) into kit 0.
- During the load the `fxp_load` hook runs 129 times. For kit 0 it writes the mark and the stored values (effect ID present).
- About 40 kits into the load loop the fx effect leaves its row (the ID row goes to 0) and comes back later: a reload of the module. The runtime reloads a module whose settings the project load changed (`dkc_settings_changed`); after a restart the settings differ from the project's, without a restart they do not. The kits loaded while the row is empty get no values from the hook (empty row: skipped).
- When the effect comes back, `Knobs::seed` (services/fx/src/knobs/seed.rs) finds `parked_hooks != hook_runs()` (the hooks ran while it was away), decides the kit "holds nothing of this effect" and writes the defaults and the mark into the live kit. That is the late second seed (`DKRT_FXP` seeds 1 to 2). The stored values of kit 0 are lost there.

## Cause

One owner (`Knobs`) decides what a kit holds of an effect from a hook counter, not from the kit. A reload of the effect while kits load makes the counter move, so the arrival overwrites values the hook had restored (kit 0), and kits loaded while the row was empty never held the values.

## Power-on **[O]**

The stock boot decodes the project from the buffer `0x4099d698` (`0x400c0d90` -> `0x400e1140` -> `0x400df95a`) before the card services attach, so the `fxp_load` hook does not run for it (counter `fxp_nload` is 0 after a boot). The emulator rig does not boot on the saved project (its restart boots on the stock project), so the power-on flow is not measured here; the hardware check has to decide it.

## DN2 1.12 **[O]**

Same hook sites (`cf.page.site.fx_array.load` etc.); not run.
