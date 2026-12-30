# Architecture review, part B: the layers (2026-12-29)

Static review by an agent that wrote none of the code. Sizes marked [I] may be off by a third; a sum per symbol was not made. The yardstick is "Style" in [the architecture page](../ARCHITECTURE.md).

## Part B: where the three layers stand

**How the numbers were obtained.** The hook blocked python and `git log`, so no per-symbol sums. **[M]** = read from the objects in `the lane of #1621` (instruction counts in each `*.dko.json` `toolchain` block, times 3.4 B, calibrated on usb-bulk: 1,384 instructions = 4,744 B text). **[I]** = inferred from the share of non-test source lines (17,270 resident lines for 146 KB). **[D]** = from the plan documents. **[NC]** = not checked.

### 1. Flashed part

| Group | Bytes (code and data) | Why flashed | Can it move? What stands in the way |
| --- | --- | --- | --- |
| Runtime object, all devices | 146 KB [D]; 41,936 instr. [M]; bss about 220 KB [M] (`DKRT_STAGE` 131,072, `DKRT_UPLOAD_BUF` 36,896, `DKRT_IO_TASK` 16,496) | | |
| boot, safe mode, fault, selection, stage 1, memory, hooks | about 40 KB [I] | must work without the card | no |
| store, writer, card, hash; Transfer | about 24 + 12 KB [I] | repairs the card | no |
| Platform, resident table, api | about 19 KB [I] | the interface | no |
| I/O task, aux, tick; `worker.rs` | about 8 + 5 KB [I] | writer needs I/O; worker is history (`docs/plans/runtime-slimming.md:111` sent it to samples) | worker: yes |
| module file routes (`storage/sdk_files.rs`, `storage_adapter.rs`, `backends/fwfs.rs`, `backends/plusdrive.rs`) | about 9 KB [I] | history | package; needs a resident-table change |
| watch | about 8 KB [I], planned 2 KB | Em's decision | stays |
| health, intro, stock_kit, speed, peer_events | about 7 KB [I] | intro runs before the package | health part only |
| settings, dlog | about 9 KB [I] | read at boot | no |
| core/ui | about 29 KB [M] (ui 6,170 + views 2,286 instr.) | three hooks, under 1 KB; the rest is history | package (`docs/plans/ui-in-system-package.md` step 4); firmware addresses for package code, three missing hooks |
| input | key-capture about 5.5 KB [M]; C and asm [NC] | key-walk hook at boot | rules could follow core/ui |
| peer-audio (Syntakt) | about 17.6 KB [M] | pump hook in the block interrupt | MAIN side to a service; info tables, hardware session |
| sample-pool | DT2 about 5.1 KB, DN2 about 8.8 KB [M]; DSP part [NC] | DN2: boot hooks; DT2: none (`runtime/platform/sample-pool/module.toml:22`) | DT2 to samples |
| plusdrive-write (DT2) | about 7.1 KB [M] | "No hook, no claim" (its `module.toml:19`) | package or service |
| usb-bulk / usb-bulk-audio | 4,871 B / about 1 KB [M] | usb-bulk writes nothing until enabled (`module.toml:21`); audio has the USB init hook | usb-bulk to a service with usb-fast |
| dsp-link (CF), health | about 2 KB, 0.65 KB [M] | hooks | no |
| dsp-voice, fx slots, dyndsp, dynfx, lfo-table, rows code, card-guard, peer-image, sdhc-large | residual: DT2 about 8 KB, DN2 about 34 KB, Syntakt about 2 KB [NC per object] | DSP and boot hooks | DN2's extra is probably the stereo stages (1,826 SHARC instr.) |
| rows table copies (Syntakt) | 39,040 stored B [D], not in the budget numbers | must exist before stock boot | build at reset, parked |

Flashed bss beyond the runtime's 220 KB (limits: DT2 827 KB, DN2 581 KB, Syntakt 319 KB): not attributed [NC].

**Growth.** Local `main` history starts 2026-11-25. Planned 108 KB including core/ui 12.4 KB [D]; runtime 142 KB on 12-18, 146 KB plus ui 28 KB on 12-29 [D]. New resident code since 11-25 (diff): `memory/` 661 lines, selection +330, `restart*` 260, `boot/events` 223, watch split in 10 files, `module_call`, `stock_kit`, `peer_events`. `runtime/platform/ui`: +16,867 / −10,411 lines.

### 2. Package (530 KB image, 218 KB bss; 117,295 instr. [M])

| Part | Size [D unless marked] | Who needs it | Really a service? |
| --- | --- | --- | --- |
| loader, install, relay, records | 150 KB (84 KB one buffer) | every module | no |
| lifecycle, ledger | 95 KB | every module | no |
| file jobs (`package/files.rs`) | 55 KB (48 KB buffer in the file) | only modules that open files | yes, or claim on use; `dk_files_*` is a core import today |
| menu, MODULES list, digikit-menu | at least 40 KB | while the menu is open; safe mode | no: on demand (option B of package-on-demand) |
| card scan | 21 KB | menu and Transfer MODULES | on demand |
| bindings (about 2,400 lines [M]), focus, lists | at least 35 KB | bindings: modules with shortcuts; focus: menu and modules | bindings to `shortcuts`; the SHORTCUTS page reads them |
| DSP loading, `dsp_stats`, playhead | [NC] | nearly every machine or effect | no; `dsp_stats` is debug |
| module_ui, parameters, settings, tables, CoreApi | about 134 KB rest [NC] | most modules | no |

### 3. Clearest failures of the entry question

- **Flashed:** core/ui (29 KB; nothing calls it without the package, `ui-in-system-package.md:30`); peer-audio MAIN side (17.6 KB on the device where a byte costs a stored byte); the module file path (file routes, `worker.rs`, plusdrive-write, usb-bulk: about 26 KB on DT2).
- **Package:** file jobs; key bindings; menu plus scan (61 KB used only while a menu is open).

### 4. Order

| # | Move | Gain | Flash | Proof | Breaks |
| --- | --- | --- | --- | --- | --- |
| 1 | Limits per layer (#1621) | stops growth | no | CI step | nothing |
| 2 | Firmware addresses and hooks for package code (ui plan step 3) | enables 3 to 5 | yes | host and assembly tests | resident table minor bump |
| 3 | core/ui adapter into the package | −28 KB, all devices | same flash | contract suite; cold boot, core-only, safe mode, reload | package +28 KB |
| 4 | usb-bulk, plusdrive-write, file routes, worker to the card | −5 KB all, −7 KB DT2, about −14 KB [I] | same flash | storage contract, upload tests | DT2 sample Transfer then needs the card part loaded |
| 5 | peer-audio MAIN side to a service | about −15 KB Syntakt | same flash | hostc tests, one Syntakt session | Syntakt voices need the service |

- **Before MIDI:** only 1, plus the rule that MIDI adds no resident-table entry.
- **Follow-up:** 2 to 5, in one flash. File buffer to bss and bindings to `shortcuts` belong to package-on-demand.
- **Not worth it:** watch, health, dsp-link, settings, dlog.

### 5. Targets

- **Flashed** (budget measure): DT2 about 160 KB, DN2 about 185 KB, Syntakt about 146 KB after moves 3 to 5. The 108 KB of November is not reachable while store and Transfer stay.
- **Package:** hold at 530 KB now. It rises to about 560 KB with core/ui; under 512 KiB only through package-on-demand.

### Harmless drift

Package size (own 1 MiB block, core-only fallback, no run lacked memory); flashed bss (RAM, not file); watch; DN2 stereo (must be patched in).

### Conflicts and decisions

- Moves 3 to 5 all depend on 2 and each needs a flash: land them together.
- To decide:
  1. May DT2 sample Transfer depend on a card part? Recommended: yes, in the package, not a service.
  2. Un-park the Syntakt table copies (32.8 KB stored)? Recommended: only when Syntakt is tight.
  3. Does watch stay resident at 8 KB? Recommended: yes.

**What would change this:** a per-symbol run on the lane's objects. The [I] rows may be off by a third.
