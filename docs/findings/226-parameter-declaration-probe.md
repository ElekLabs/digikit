# Probe 1: do const tables carry the declarations of real modules?

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Nothing below is **[V]**: a second agent has not checked it against image bytes. DT2 OS 1.17, DN2 OS 1.12, Syntakt OS 1.42. Plan: `docs/plans/extensible-architecture.md` 4.2 to 4.4, 4.10, Phase 1 (the plan lives in the lane `arch-plan`; its section numbers are used here).

**Method.** The first version of this finding was a paper study. This one adds the measuring part. The prototype is `prototypes/declaration/` (not for merge; nothing shipped is changed except one line in the root `Cargo.toml` that makes the prototype a workspace member). It holds the header `include/dk/platform/declaration.h`, prototype copies of `pluck`, `shot` and `ascend` in the table form (`modules/*/probe/`), a Rust crate with the one reader and the lowering through the existing `machines` and `fx` collections, `pack.sh`, and the test `tests/rows.rs` (5 tests, pass). Sizes come from the repository's own packer (`patchkit pack --addrmap`); rows come from the services' own `lower` over their own collections, on the host, no emulator and no firmware.

## Verdict

**The agreed design carries all three real modules, and it is a little smaller for the two modules with real work and a little larger for the plainest one.** Nothing found argues against it. Six small decisions are for Em (see "Decisions for Em"); none changes the shape.

1. **Size [D].** Packed file, bytes, old to new, with the packer's export entries added by calculation because the shipped packer lists only the shortcut tables (see 1.1): `pluck` 5520 to 5572 (+52, +0.9%) on DT2; `ascend` 5114 to 5060 (-54); `shot` 43312 to 42860 (-452, -1.0%) on DT2. The 72-byte entry and its five relocations cost about 112 bytes a parameter; the `init` code, the glyph and text calls and the 4 to 12 service imports they replace cost about the same. The gain is in the module with the most calls (`shot`).
2. **Same rows [D].** The records and DSP words `machines` and `fx` write are identical from the tables and from today's builder calls for `pluck` on DT2, `ascend` on DT2 and DN2, and every DSP word of every module on every device (`shot` on DT2, DN2 and Syntakt; `pluck` on DN2). Two differences remain, both explained (1.2): the DN2 knob-page tab of `pluck` ("PLUCK" becomes "PLK"), and the callbacks of `shot`'s canvas pages (four words), which point at the page functions instead of at three adapters. Neither comes from the shape of the tables: the first is the rule for the made page, the second the planned change of the callback signature.
3. **Open questions answered where the host can show it [D].** `init` may be NULL (1.3). The packer reads the tables with the same decoder as the service, by one small memory trait with two implementations (1.3). The checks split cleanly (1.3).
4. **DRY [D].** Separate tables for machines and effects cause no duplication that one table would avoid (1.4). What is repeated in the prototype is listed with where each piece would live.

**What changed against the first version of this finding** (Em, 2026-12-21, now in plan 4.4):

- **[C] No unit table with a kind.** `dk_module_machines` (identity) and `dk_module_effects` (identity, routes, default route, mix) are tables of their own, filters later; `dk_module_parameters` is shared and its `unit` names the machine or effect; `dk_module_pages` is for custom canvas pages of machines only.
- **[C] No stock entry.** The filter's stock cutoff is not a parameter entry (`DK_PARAM_STOCK` is dropped); a page bind may point at a stock parameter later (4.5, filters).
- **[C] Values** are knob steps (step x 256); an effect adds the decimal range its DSP reads. **IDs** are add-only. `set_bound` is a field (`above`, `min_gap`); `set_turn_scale` stays a call. A parameter says its **scope** (per track or per kit).
- **[C] One reader of module tables**, today `services/shortcuts/src/tables/`; the prototype's copy of it is the proposed shared part.
- **[C] The first version's ascend entries gave `min`, `max` and `def` words (DIR as -64 to 63 steps).** The effect lowering never reads them: an effect's knob is always the stock 0 to 0x7f00 word and the effect maps it onto `dsp_min` to `dsp_max` (section 2). In the built `ascend` an effect parameter gives only the decimal range; the packer refuses a word range on an effect parameter.
- **[C] "A plain module grows by about 100 to 250 bytes"** was an estimate: measured, +52 for `pluck` and negative for the others.

## 1. What was measured

### 1.1 Size

Built and packed with `patchkit pack --addrmap` for every device each module supports. The new forms have no `init` code (pluck, ascend) or a shorter one (shot), no imports of the builder calls, and the tables. `[uses]` rows stay in the prototype modules unchanged: the header is read before any module code runs, so the packer must still write `machines.param_rows` and `machines.page_rows` (derived from the tables, 12 bytes each when non-zero; the loader sizes the collection and checks the module against them: `CollectionSize::of(keys)`, `check_commit`). The shipped packer lists only the four shortcut tables as exports, so the new packed files lack the export entries they would have. Those are **added by calculation**: the header table costs 8 bytes for the `EXPORTS` entry plus 8 for each item (`dkheader::table_size`): 4 items for `pluck` and `ascend` (machines or effects, parameters, each with its count) = 40 bytes; 6 for `shot` (adds pages) = 56.

| Module, device | Old file | New file as packed | Export entries (calculated) | New file | Change |
| --- | ---: | ---: | ---: | ---: | ---: |
| pluck, DT2 | 5520 | 5532 | 40 | 5572 | +52 |
| pluck, DN2 | 5536 | 5548 | 40 | 5588 | +52 |
| ascend, DT2 | 5114 | 5020 | 40 | 5060 | -54 |
| ascend, DN2 | 5114 | 5020 | 40 | 5060 | -54 |
| shot, DT2 | 43312 | 42804 | 56 | 42860 | -452 |
| shot, DN2 | 43328 | 42820 | 56 | 42876 | -452 |
| shot, Syntakt | 39616 | 39108 | 56 | 39164 | -452 |

What makes the difference, DT2, bytes (a symbol's size is from the address map; "strings" is the remainder: the new `id` strings, and padding):

| | image | reloc (8 each) | import (32 each) | registry |
| --- | --- | --- | --- | --- |
| pluck | 3232 to 3356 (+124): `init` -212, parameters +288, machines +16, counts +8, strings +24 | 232 to 248 (29 to 31) | 128 to 0 (4 imports) | same, +40 exports |
| ascend | 2746 to 2796 (+50): `init` -306, parameters +288, effects +32, counts +8, strings +28 | 240 to 248 | 160 to 0 (5 imports) | same, +40 exports |
| shot | 29520 to 29460 (-60): `init` -546 (696 to 150), three adapters -60, parameters +360, pages +128, machines +16, counts +12, strings +30 | 6368 to 6304 (-8 relocations) | 1472 to 1088 (12 imports; `dk_machine_param_get/set` stay) | same, +56 exports |

Per entry: a parameter is 72 bytes and five relocations (id, unit, label, short label, glyph) = 112 bytes; a machine 16, an effect 32, a page 64 bytes. **Waste inside an entry:** the one parameter table has the machine-only fields (feel, role, flags, click, arg), the effect-only fields (display, `dsp_*`) and the bound (`above`, `min_gap`) in every entry: about 35 of the 72 bytes are fields its unit never uses, so about 140 bytes in `pluck` and in `ascend`. That is inside the totals above.

**What the reader would add in a service [O, estimated from the shipped `shortcuts.dks`, not built].** The shortcuts reader on ColdFire is: exports 362, memory 404, generic table walk and field reads 936 (`table` 610, `field`, `text`, `half`, `of`): about 1.7 kB; its action decoder 878 and key-binding decoder 502 (calls into the shared part included). So the shared part is about 1.7 kB, already in `shortcuts.dks` and moved, not added; each service that reads tables links its own copy, because each service is its own file. New decoders, by size of the field count: machines 0.3 kB, effects 0.5 kB, parameters 1.1 to 1.4 kB (20 fields), pages 0.9 kB. `machines` reads three of them (about 2.4 kB), `fx` two (about 1.7 kB). Against that, the per-call code goes: in the shipped `machines.dks` the seven collection methods named here take 2.1 kB (`page_add_param` 534, `add_machine` 432, `machine_add_page` 368, `bind` 210, `param_on_click` 194, `page_bind` 190, `param_range` 182), in `fx.dks` six take 1.7 kB (`fx_add_page` 626, `page_add_fx_param` 396, `add_fx` 272, `param_glyph` 158, `fx_routes` and `fx_mix` 128 each), and the exported wrappers come on top. The commit and the lowering stay. So the net per service is of the order of zero to plus 1 kB; the arena rows (`core.arena`, `machines.voice_cost`) of the new modules are not measured (no emulator run).

### 1.2 Same rows

The test builds, for each module and device, the collection of the service in two ways and runs the service's own `lower` over both:

- **Today:** the builder calls of `init`, replayed on the collection (`today.rs`; copied from the `init` source, not executed). A check ties the replay to the real old image: every symbol it names and every parameter text is in the packed old module.
- **Tables:** the packed new module is loaded into the fake core (relocations applied, exports set), read by the one reader, and the collection filled from what it read (`machine_collection.rs`, `effect_collection.rs`). The knob page is made from the machine or effect and its parameters in table order.

Then the test compares the records `lower` writes (byte for byte), the voice rows of each machine (the ranges per knob position, the latch mask, the range per word), the callback arguments, the glyph address of each parameter row, the display step of a tune word, and for an effect the route flags and the default words of its row. An address (a glyph, a callback) differs in every build, so each is compared by the symbol it points to (each name has one stand-in address on both sides). The test is sensitive: changing one default in the replay fails it.

| Module, device | Records | DSP words (voice ranges, latch mask, route flags, defaults) | Callback and glyph addresses by symbol |
| --- | --- | --- | --- |
| pluck, DT2 | identical (460 bytes) | identical | identical |
| pluck, DN2 | **1 difference** (556 bytes) | identical | identical |
| ascend, DT2 and DN2 | identical | identical | identical |
| shot, DT2, DN2, Syntakt | **1 difference** (4 words; 864, 960, 864 bytes) | identical | glyphs identical; the page callbacks differ by one hop |

**Difference 1: the DN2 knob-page tab of `pluck`** [D]. The PAGE record's tab text is "PLUCK" from the builder calls (`dk_machine_add_page(m, "Pluck", "PLUCK")`) and "PLK" from the tables, because the made knob page takes the machine's `short_label`. DT2 and the Syntakt have no PAGE record, so no difference there. `shot` has the same text for machine and page ("SHT") and `ascend` for effect and page ("ASC"): no difference. `lower` already has a rule for a machine with no page of its own (the capitals of its name for both), which would give "PLUCK" for `pluck` and "SHOT" for `shot`'s tab: either rule changes one module. See decision 1.

**Difference 2: `shot`'s page callbacks** [D]. Four words of the native page records (the draw of the controls page, the draw of the wave page, and the input of each) point at `shot_controls_draw`, `shot_range_input` and `shot_range_draw` from the tables, and at the adapters `controls_draw`, `range_input` and `range_draw` from the calls. That is the plan's change on purpose: `dk_page_draw_fn` and `dk_page_input_fn` take `arg` first, `pages.c` gains the parameter, and the three adapters (20 bytes each) go. The behaviour is the same (an adapter ignored `arg` and called the function). The test asserts exactly these pairs, so an unexpected change in any other word fails.

**What did not differ, and is worth saying:** the knob positions and the tune slot (DT2 stock TUNE knob, none on DN2 and ST), the latch mask of SMP, the ranges of SMP and PLAY, the row templates, the order of the three page binds, the click callback and its argument, the effect's route flags (send only, default send) and the float defaults of `ascend` (0.10, 63, 0.5, 0.45).

### 1.3 The open questions

- **May `init` be NULL when a module only has tables?** Yes [D]. The packer accepts `const dk_module_def dk_module = {0};` and writes `init -` (the packed `pluck` and `ascend`: no init, no imports, and the test asserts it). The loader runs `module_begin` and the commit for every module and calls `init` only `if init != 0` (`runtime/core/src/rs/src/package/loader/load.rs:318`). **[O]** Not run through the loader: probe 3 (the assembly test) should show a table-only module committing. One thing to design: today the collection's scratch is sized from the module's header (`module_scratch_bytes(keys)`, from `[uses]`); a table-driven commit needs no collection during `init`, so the scratch can be sized from the table counts at the commit.
- **How does the packer read the tables?** With the same decoder [D]. `TableMemory` (inside, word, half, byte, pointer) has two implementations: `ModuleMemory` over the core (the service) and `ImageMemory` over the built image and its relocations (the packer; a non-null pointer word must carry a base-relative relocation, as `ImageReader::target` demands today). `ModuleTables` takes the memory and an `Exports` (the header items in the service, the symbol map in the packer). The test reads the packed `pluck`, `ascend` and `shot` both ways and gets equal declarations (addresses compared as image offsets). Today the packer decodes actions and key bindings a second time in `patchkit-module/src/module_shortcuts/` (183 lines) beside the service's decoder (`shortcuts/src/tables/module_tables.rs`, 226 lines); with the trait that second copy goes. The packer also writes the exports of each table (8 more names; its `Exported` list and the reader's `TableName` state the same facts: one descriptor from `sdk/decl`).
- **Which checks belong where?**
  - **Reader, in the service, always** [D]: the structural checks, because a file may be damaged or hand-made whatever the packer did. The test shows a count over the limit (`E_TABLE_FULL`), entries that run past the image, an entry smaller than version 1 and a text outside the image all refused and never read past the image.
  - **Packer, static, fail the build** (no device, no firmware): `size` at least version 1 and a multiple of 4; counts within limits; ids well formed and unique in the unit, and as name hashes; `unit` names a machine or effect of the module; `min < max`, `def` inside, the range fits its row template (`row_range` has no device input); fields on the wrong kind of unit refused (word range on an effect; `dsp_*`, latched, role, click on the wrong side); `above` names a parameter of the same unit; a bind's index is a parameter of the page's unit; callbacks and glyphs are even addresses inside the image; the add-only lock file; the DSP descriptor's `n_params` equals the unit's count; the word count against every target's `param_slots` (today `E_PARAM_FULL` at load, from `devices/*.toml`); the `[uses]` rows derived.
  - **Service, at load, needs the device or the others loaded:** knob positions and the tune slot (`Profile`), the stock row of each template, free rows (`check_commit`), a page device's page rows, `E_DECL_FULL` against the pools.
  - **Once, in both:** the semantic checks over the decoded declaration (the packer's static list) are one function over `Declaration`, called by the packer at pack time and by the service at attach, so there is one list. **[O]** not written in the prototype; today the same rules are spread over `collection.rs`, `commit_check.rs` and `lower.rs`.

### 1.4 Is the design DRY and composable?

**Shared by `machines`, `fx`, `shortcuts` and the directory, and where it lives.** A new `no_std` crate (suggested `runtime/core/module-decl`; not `runtime/core/tables`, which is the firmware tables), used by the services, the system package (the directory) and `patchkit-module`:

| Piece | Prototype file | Today |
| --- | --- | --- |
| `TableMemory` and its service implementation | `module_memory.rs` | `shortcuts/src/tables/module_memory.rs` (copy here) |
| `Exports` and its service implementation | `module_exports.rs` | `shortcuts/src/tables/module_exports.rs` (copy here) |
| the generic table walk and field reads | `module_tables.rs` | `shortcuts/src/tables/module_tables.rs` (the generic half) |
| the decoders, one file for each table | `identity.rs`, `machine_def.rs`, `effect_def.rs`, `parameter_def.rs`, `page_def.rs`; later `action_def.rs`, `key_binding_def.rs` (moved from `shortcuts`) | actions and bindings only, twice (service and packer) |
| `Declaration` (what a module declares, read once) | `declaration.rs` | none |
| the semantic checks over a `Declaration` | not written | spread |
| the layout (offsets, counts, limits) | constants in each decoder and in the header | `[limits.module_shortcuts]` of `sdk/decl`, generated |

What stays in each service is only what is the service's: `machines` fills its `Build` and lowers it (`machine_collection.rs`, 74 lines), `fx` the same (`effect_collection.rs`, 57 lines). The directory asks `Declaration` for a parameter by id and keeps no copy. `shortcuts` keeps its actions and bindings (its own tables and types) and loses its reader.

**Where the prototype had to repeat something:**

1. **The layout is stated in four places:** the C header, and the constants of four decoders (offsets, stride, limit). A fifth would be the packer's. The shipped actions table avoids it by generating the offsets from `sdk/decl` into `dkrt_sdk::shortcuts` and `limits.h`; the new tables need the same (`[limits.module_declaration]`), or the first appended field breaks one of the copies.
2. **`cs()` in both collections.** The shipped `Build` takes C string pointers, so the text read as a `String` is turned into a C string to be copied back into a fixed field. When the builder calls go, `Build` takes the text as it is (the one place that checks its length and refuses an empty one).
3. **The loop over a unit's parameters** is written in both collections (add the unit, make its knob page, one parameter at a time, set the glyph): about 15 lines each. The two differ in what a parameter sets (row, role, latch, click, range against kind and float range), so a shared helper would have to be a callback. Not shared; it is small.
4. **`Build` is filled two ways** (the SDK calls and the tables) while both exist. That is the migration, and ends with the calls.
5. **The device facts** (`Profile` of DT2 and DN2) are copied from `services/machines/tests/build.rs`, and the Syntakt's from `devices/syntakt.toml` by hand: there is no shared fixture of the three profiles. Test code only; two other tests in the crate would use it.

**Do separate tables cause duplication that one table would avoid?** No. A machine and an effect start with the same three texts at the same offsets, and one decoder (`identity.rs`, 29 lines) reads both. What is stated twice is a table name with its limit (one constant each, `TableName`), a 10-line verb, and a field of `Declaration`; a new kind of unit repeats those three and changes nothing else. One table with a kind would put the routes and the mix (12 bytes) in every machine and need a `match` on the kind in every reader, and a new kind would change the entry for everyone. The real cost of sharing is on the other side: the one `dk_module_parameters` table, which the plan chose and Em agreed, carries about 35 bytes in each entry that its unit never uses (1.1). If that size mattered, the effect-only fields could be a second table `dk_module_parameter_maps` later; it does not matter at the sizes measured.

**Composable:** a unit is added by a table, an identity decode and a collection; the parameter table, the page table, the reader, the packer's checks and the directory do not change. A parameter with no `unit` is a module setting and needs no collection.

### Decisions for Em

1. **The tab of a machine's knob page (DN2).** The made page takes the machine's short name, so `pluck`'s tab changes from "PLUCK" to "PLK" on DN2 (nothing else changes). Options: (a) accept; (b) tab = capitals of the label (the rule `lower` has today for a machine with no page), which changes `shot` ("SHT" to "SHOT"); (c) an optional `page_short_label` in the machine entry. **Recommendation: (a).** It is the machine's own short name, one name fewer to keep in step, and no sound changes.
2. **`init` may be NULL.** Recommended; confirm with the assembly test in probe 3.
3. **One memory trait, so the packer and the service share the decoder, and the actions and key-binding decoders move into the same crate.** Recommended; it removes the packer's second decoder of actions.
4. **Page draw and input take `arg` first.** Recommended; it removes three adapters in `shot` and is the one place the table needed a signature change.
5. **No word range on an effect parameter.** Recommended: the packer refuses it. The effect's knob is the stock word; only the decimal range is declared.
6. **`scope`.** The value is implied by the unit (a machine's per track, an effect's per kit). The field is decoded and read by nothing in the prototype. **Recommendation:** it is required only on a parameter with no unit (a module setting), and the packer refuses a unit parameter that disagrees with its unit. Em agreed the field; this only says when it is read.

## 2. What each module does today


**pluck** (`modules/machine/digikit/pluck/src/module.c:7-20`). One machine, one page, four parameters. Per parameter: `dk_machine_page_add_param` plus `dk_machine_param_set_glyph`. 10 builder calls. DSP word order is the call order, stated only in a comment (`module.c:1-2`).

**ascend** (`modules/fx/digikit/ascend/src/module.c:6-22`). One effect, routes SEND, one page, four parameters. `dk_fx_page_add_param(p, name, short, kind, min, max, def)` takes **floats**: RATE 0.04 to 0.30 default 0.10; DIR -64 to 63 default 63 (bipolar display); DENS and DEPTH 0 to 1. 11 builder calls.

**shot** (`modules/machine/digikit/shot/src/module.c:39-134`, `pages.c`). One source file for all three devices (`module.c:1-4`). 31 builder calls:

- 5 parameters on one knob page: SMP (range 0 to 15, row SLOT, glyph, latched, click handler), START, END, PLAY (range 0 to 3, row PLAY), PITCH (role TUNE).
- A canvas page "controls" (`DK_PAGE_STOCK_OVERLAY`) with 5 binds, and a canvas page "wave" (`DK_PAGE_WIDE_CANVAS`) with 2 shared binds and one local bind (`module.c:73-85`).
- `init` also opens the pool, settings, files and ui and starts the picker (`module.c:87-96`); `fini` stops it. This is code, not data.
- Three adapter functions only change a draw or input function's signature (`module.c:21-37`).
- The picker sets SMP through `dk_machine_param_set(track, word, index << 8)` and reads it with `dk_machine_param_get` (`module.c:113,131`). These are the only callers outside a test fixture [D, finding 208 section 9].

**resonator filter** (PR #689, `git show FETCH_HEAD:modules/filter/digikit/resonator-bank/src/module.c:118-126`). That PR is old: it uses `dk_module_ctx_add_filter`, `dk_filter_add_page`, `dk_page_add_param` and the old frame type `dk_page_frame`, which main no longer has. Only its shape is used here. One filter, two module parameters (SPRD default 64, Q default 20), one canvas page whose draw function reads `word_values[0..2]`. `word_values[0]` is FREQ, the **stock** cutoff. The DSP gets only "the adapter's two knob words" (`resonator_bank.s`, `_rbnk_coef`). So page word numbers are the DSP word numbers plus one **[D]**.

**An extra LFO** (invented). Rate, depth, phase, sync, destination. No DSP words.

Other modules on main: `freqshift` (5 parameters, 4 glyphs, one route), `tb303` (6 parameters, one range, 3 without glyph), `analog`, `bd`, `pd` (4 parameters each), and the fixture `cal-kernels` (five machines in one module). Seven of the eight real modules are as plain as `pluck`. Only `shot` has pages, handlers or roles [D, `git grep`].

### How a declaration reaches the DSP today

- The builder calls fill a collection (`services/machines/src/build/collection.rs:42-63` `CParam`; `services/fx/src/builder.rs` `CParam`). A machine's word number is the order of declaration across the machine's non-canvas pages (`services/machines/src/build/lower.rs:123-141`). A machine has one knob page (`lower.rs:109`).
- A word is stored as a signed halfword of 1/256 knob steps, so a range outside -128 to 127 is refused (`collection.rs:231-241`). The machine's DSP reads that word as it is (`sdk/decl/machine.toml:15-17`, words 0 to 0x7f00).
- **Effects store the same word.** The knob is a copy of a stock Delay row, a raw 0 to 0x7f00, and the tick maps it linearly to `[min, max]` as a float (`docs/design/fx-host-model.md:11`; `services/fx/src/fxpage/record.rs:87,101`). The float default is turned into a word the same way (`record.rs:87`). So "machines use whole steps, effects use decimals" is a difference in the **DSP side**, not in what is stored **[C]**.
- The device decides where a word lands: DT2 `param_slots = [1,2,4,5,6,7]` (6 words), DN2 8 words, Syntakt 7 words (`devices/digitakt-ii.toml:765`, `devices/digitone-ii.toml:713`, `devices/syntakt.toml:314`). A project stores values by slot. A word past the device's slots is `E_PARAM_FULL` at load (`lower.rs:146`).
- The test rig already reads parameters from `build/gen/gallery.json`, which `module:check` writes after running `init` in an emulator (`packages/sharc-rig-kit/src/spec.ts:225-238`; `docs/MODULE-AUTHORING.md:446`). The table makes that run unnecessary for parameters.
- `[uses]` rows are measured by the same emulator run (`docs/MODULE-AUTHORING.md:444`).

## 3. The shape as built

The header is `prototypes/declaration/include/dk/platform/declaration.h` (hand-written, ColdFire sizes, `_Static_assert`s on the sizes and the offsets that matter). Four tables, each exported under a fixed name with its `_count` (the pattern of `dk_action_def`: `size` first and the stride, a reader uses what `size` covers, an appended field reads 0 in an old entry).

| Table | Entry | Bytes | Read by | Fields |
| --- | --- | ---: | --- | --- |
| `dk_module_machines` | `dk_machine_def` | 16 | `machines` | id, label, short label |
| `dk_module_effects` | `dk_effect_def` | 32 | `fx` | the same three, routes, default route, MIX default (read only with `DK_EFFECT_MIX_SET`: 0 is a value) |
| `dk_module_parameters` | `dk_parameter_def` | 72 | the owner of `unit`, the directory | id, unit (NULL: a module setting), label, short label, glyph, `min`, `max`, `def` (words, machines), feel (`DK_ROW_*`), role, display kind (effects), flags (`LATCHED`, `NO_MOD`), scope, `dsp_min`, `dsp_max`, `dsp_def` (effects), `above` and `min_gap` (the bound, was `set_bound`), `on_click` and `arg` |
| `dk_module_pages` | `dk_page_def` | 64 | `machines` | unit, label, short label, flags, draw, input, arg, eight binds by encoder (none, a parameter by table index, or the page's own control) |

Rules, as built and as the reader and the test treat them:

- Table order of `dk_module_parameters` is the DSP word order of each unit. `[P_SMP] = {...}` with an enum ties the order to the names (a designated initialiser; no generated index header, which would be circular).
- The knob page of a machine or effect is **made by the service** from the unit and its parameters in table order; its name and tab are the unit's label and short label (difference 1). A page table lists canvas pages only; a module with none has none. The pages of a machine come in table order after the knob page, and a bind row is written by encoder (today, in call order: the same for `shot`, whose calls are already in encoder order).
- A value is a word (step x 256): `64 << 8`, no macro. A zero field must not hide a choice, so a machine parameter writes its `max` (the default range is not 0 to 127).
- No `DK_PARAM_STOCK`. A filter's stock cutoff is not in the table; a page bind may name a stock parameter later (plan 4.5).
- The reader checks a pointer field is null or an even address inside the module's image; the packer (stricter) also needs the relocation.
- The effect-only and machine-only fields of one entry are refused on the wrong unit by the packer (not built).

## 4. The modules in the new form

`pluck`, `ascend` and `shot` are built (`prototypes/declaration/modules/*/probe/*/src/module.c`); the rest is paper.

### pluck (built)

One machine, four parameters, no `init` (`const dk_module_def dk_module = {0};`). 10 builder calls and the `module_ids.h` include are gone. Identical rows except the DN2 tab (difference 1). The page tab "PLUCK" is lost; so is the `DK_MACHINE_ID_PLUCK` constant (the machine's index is its place in `dk_module_machines`, which must match `module.toml`: a packer check).

### ascend (built)

One effect with `.routes = DK_ROUTE_SEND, .route_def = DK_ROUTE_SEND`, four parameters with `.display` and the decimal range. The default RATE 0.10 in 0.04 to 0.30 is not a whole step (29.3): the service turns the float default into the word (`fxpage/record.rs:87`), as today. No word range is written (see [C] in the verdict). 11 builder calls and 5 imports gone. Identical rows.

### shot (built)

Five parameters (SMP with `DK_ROW_SLOT`, `DK_PARAM_LATCHED` and `on_click`; PLAY with `DK_ROW_PLAY`; PITCH with `DK_ROLE_TUNE`), two canvas pages with five and three binds, and `init`/`fini` unchanged except for the 31 builder calls (pool, settings, files, ui and the picker are code and stay). The picker still calls `dk_machine_param_get/set` by word number, so `shot` keeps the `machines` need; plan 4.4's `dk_param_get/set` by id (system package) replaces them later. `pages.c` takes `arg` first (difference 2). The one encoder bind that is not a parameter (`[6] = {DK_BIND_LOCAL, 0}`) works as a local control. 12 imports gone.

| Need of `shot` | Where it went | Exception? |
| --- | --- | --- |
| Range, row template, glyph, latched, role | fields of the entry | no |
| Click handler with `arg` | `on_click`, `arg` | no |
| Two canvas pages, draw, input, flags | page table | no |
| One parameter on two pages, a local control | binds of the page table | no |
| Encoder positions that differ from the knob slots | the page table (A=PITCH, B=PLAY, D=SMP, E=START, H=END) | no |
| START stays below END (#1220) | `above`, `min_gap` on END (not on main: `Build` has no field yet) | no: data |
| `dk_machine_page_set_turn_scale` (#1220) | stays a call from `draw` (follows the zoom of the page on screen) | **yes** |
| Pool, picker, settings, files, ui | `init`, `fini` | **yes**, and stays code |

### resonator filter (paper, corrected)

PR #689 is old (it uses `dk_module_ctx_add_filter`, `dk_filter_add_page` and the old frame type; only its shape is used). One filter, two module parameters (SPRD default 64, Q default 20), one canvas page whose draw reads `word_values[0..2]` = stock FREQ, SPRD, Q; the DSP gets only SPRD and Q. **No stock entry now:** the filter table (later) gives identity; `dk_module_parameters` holds SPRD and Q with `unit = "rbnk"` (table indexes 0 and 1); the page table binds encoder 0 to the stock cutoff, which needs a bind kind for a stock parameter (named by machine and label, plan 4.4) and encoders 1 and 2 to SPRD and Q. The index shift (page word n is parameter n-1) moves into the page's bind rows, where the first version put it in a table entry. **[O]** Whether `word_values` carries the stock word at index 0 in the page state on main: only the old PR was read. **[O]** Needs the stock bind kind, which belongs to Phase 5.

### An extra LFO (paper, unchanged)

Rate, depth, phase and sync fit as parameters with no unit (module settings): integers (`DK_FEEL_*`), not words, so the halfword limit does not apply. The IDs matter: they are saved with the project. Its destination is a reference to another parameter: a new kind (`DK_PARAM_REF`, a 32-bit id hash, the list supplied by the system package), not a word. Rate means Hz or a division by sync; phase wants "deg": that is value text, which the design-system work owns (`docs/design/design-system.md:181`), so the first appended field after version 1 is the value-label formatter. No `enabled_if`: `dk_cells` already lets a page change its cells on every event.

## 5. The decisions of the first version, as they stand

- **Whole steps against decimals.** Em agreed: every stored value is a word; an effect adds a decimal map for its DSP (section 2 shows both kinds already store the same raw word). `shot` and #1220 use sub-step words (a low byte of 85 at zoom 4; `min_gap` in raw words).
- **Callbacks in a table.** Fine: `dk_action_def` already holds function pointers. **[D]** The reader accepts a callback only if it is even and inside the image (tested); relocation is the loader's work. **[O]** Whether a service may call a module callback before `init` returns is not needed here: the service only stores the address, as today.
- **Canvas pages.** A page table, optional; binds by encoder remove today's unchecked case of two binds on one encoder (`collection.rs:299-310`).
- **Differences per device.** None in the tables; the service owns the number of words (DT2 6, DN2 8, Syntakt 7), where a word lands, the tune role, page rows. The test lowers the same tables on all three (1.2). **[O]** Whether the second canvas page exists on DT2 and DN2 without #1220 is not in the rows: the lowering writes it on all three devices (the Syntakt rows above are 864 bytes like DT2); what a device shows is not measured.
- **#1220's calls.** `set_bound` becomes `above` and `min_gap`; `set_turn_scale` stays a call (renamed `dk_page_turn_scale_set`, returning `DK_E_*`). A callback in the page table is not worth one caller.
- **Stable IDs, versions.** The ID is `module id / unit id / parameter id`. Today none exists: a project stores values by slot, so a reorder remaps saved data (`devices/digitakt-ii.toml:765`). Add-only (Em, 2026-12-21): a lock file beside `build/gen/module_ids.h`; the packer refuses a removed, renamed or reordered id and accepts an append; because table order is DSP word order the lock also guards the DSP. Retirement needs a placeholder, added at first need. **[O]** Not built.
- **`dk_machine_param_get/set`** become `dk_param_get/set(track, id, &value)` in the system package, refused while a trig is held.
- **Modulation.** `DK_PARAM_NO_MOD` opts out; the default allows. The field is permission, not a guarantee: the destination list is what is [O] on every device (finding 200 line 43), and the stock LFO tick clamps to 0 to 0x7f00 whatever the declared range (finding 200 line 36; `shot` guards for it). `max` is the knob's, not the modulated word's.

## 6. SDK calls that break a rule in plan 4.10

Where a call runs is read from `runtime/core/src/rs/src/package/imports.rs:109-175` (`row` is served by the resident core, flashed; `own` by the system package), from `provided = true` in `sdk/decl/imports/*.toml` (a service loaded from the card), and from `requires = "core/..."` (an image module under `runtime/platform`, flashed: `docs/design/design-system.md:400`). All 167 imports fall into one of those. Marks: **[D]** read once here; none is **[V]**.

Numbers by place: resident core 40, system package 29, platform modules 47 (`ui` 30, `usb_bulk` 10, `input` 3, `dsp_link` 2, `sdhc_large` 2), services 51 (`machines` 14, `sequencer` 12, `samples` 10, `project` 7, `fx` 6, `svc-test` 2). That is 167.

### Runs in a service loaded from the card: no flash needed

| Calls | Rule broken | Replacement | Mark |
| --- | --- | --- | --- |
| `dk_machine_add`, `_add_page`, `dk_machine_page_add_param`, `dk_machine_param_set_range/_row/_glyph/_latched/_role`, `dk_machine_param_on_click`, `dk_machine_page_set_canvas`, `_bind`, `_bind_local`; `dk_fx_add`, `_add_page`, `dk_fx_page_add_param`, `dk_fx_param_set_glyph`, `dk_fx_set_routes`, `dk_fx_set_mix` (18) | verb before noun; handles returned; every `void` setter fails silently and reports at the end of `init`; `const char *` text | the tables (section 3). The `machines` and `fx` services read the tables; `dks/src/builder.rs` of both and the `Builder` collections go | [D] `services/machines/dks/src/builder.rs`, `services/fx/dks/src/builder.rs` |
| `dk_machine_param_get/set` (2) | value and status in one int; its own error list; click-flow rule | `dk_param_get/set` by ID (5.9). Runs in the system package once parameters move there | [D] `imports/machines.toml` (`wrapper = "fw"`) |
| `dk_machine_param_set_bound`, `dk_machine_page_set_turn_scale` (PR #1220, unmerged) | the same, and `set_turn_scale` returns a status | `set_bound` becomes `above`/`min_gap`; `set_turn_scale` stays, renamed `dk_page_turn_scale_set` and returning `DK_E_*` | [D] PR 1220 head |
| `dk_sample_pool_*` (10), `dk_sequencer_*` (12), `dk_project_*` (7), `dk_svctest_*` (2) | `dk_sample_pool_*` and `dk_sequencer_*` are consistent already (`open(ctx, &h)`, `i32` returns). Errors: separate lists for samples and sequencer (finding 208 section 9). `dk_project_*`: no handle, `void *` outputs, `dk_project_status` returns a bare `u32`. `dk_sequencer_on_pass` has `fn, arg` after the handle (fine) | statuses folded into `DK_E_*`; `dk_project_*` get `dk_project_open` and typed outputs | [D] names and signatures; [O] the exact error lists, not compared |

### Runs in the system package (loads from the card): no flash needed

| Calls | Rule broken | Replacement | Mark |
| --- | --- | --- | --- |
| `dk_files_*` (13), `dk_settings_*` (4), `dk_files_read` | open is consistent (`dk_files_open(ctx, &f)`). `dk_files_list` puts `arg` **last** after `notify` (`files_event_fn`: `arg` last, `handles.toml`); `const void *hash4`, `void *buf` | callback type with `arg` first; typed `dk_hash`; the rest unchanged | [D] `imports.rs:126,136-148` |
| `dk_host_register` | `host_cmd_fn` has **no `arg`** (`handles.toml`) | a callback with `arg` first and a typed request | [D] `imports.rs:127` |
| `dk_module_ctx_device`, `dk_module_ctx_runtime_version`, `dk_workbench_register`, `dk_workbench_register_queries`, `dk_record_add`, `dk_service_declare_{kind,slot,hook,export,resource}` (5), `dk_dsp_stats_ctl`, `dk_dsp_stats_read` | `dk_module_ctx_device` has no verb; `dk_workbench_register(ctx, const u8 *descriptor, size)` untyped; `dk_service_declare_*` `const void *entry`; `dk_dsp_stats_read` returns a count as `u32`; group names inconsistent | typed descriptors; `dk_module_device_get`; `dk_stats_*` | [D] names and signatures |

### Resident in the flashed core: a change that alters arguments or errors waits for the Phase 5 flash

| Calls | Rule broken | Replacement | Mark |
| --- | --- | --- | --- |
| `dk_alloc`, `dk_free`, `dk_log`, `dk_log_event`, `dk_sink_set`, `dk_span_sink_set`, `dk_time_blocks`, `dk_fw_alloc`, `dk_fw_free`, `dk_fw_block_read`, `dk_hash32_*` (3), `dk_device_track_count`, `dk_selected_track` | no `<group>_<noun>_<verb>` (`dk_log`, `dk_alloc`); `dk_sink_set(u32, u8 *sink)` is an untyped pointer; `dk_fw_block_read` returns `i32` with its own meaning | new names added in the system package as thin wrappers over the resident rows: the **name** can change with no flash if the package adds an `own` entry that calls the resident function. An **argument or error change** needs the flash | [D] `imports.rs:106-175`; [O] whether the package can call a resident function by the row for a differently named import without a flash |
| `dk_io_post/cancel/wake`, `dk_helper_run/wait`, `dk_job_post/cancel` | callbacks have `arg` first (fine). Their own status lists (`DK_JOB_E_*`, `DK_IO_E_*`) | fold the lists into `DK_E_*` | [D] `handles.toml`; the error values themselves not compared [O] |
| `dk_intro_take` | `intro_frame_fn` has `arg` **second** (`u32 tick, void *arg`) | `arg` first | [D] `handles.toml` |
| `dk_debug_*` (12) | no noun/verb pattern; `u32` returns that are values and statuses mixed (`dk_debug_peek`, `_poll`) | one `dk_debug_<noun>_<verb>` family; most have no module caller | [D]; [O] who calls them |

### Platform modules (image objects): wait for the Phase 5 flash

| Calls | Rule broken | Replacement | Mark |
| --- | --- | --- | --- |
| `dk_ui_view_open`, `dk_ui_view_toggle`, `dk_ui_popup_open`, `dk_ui_progress_open`, `dk_ui_menu_new` | return a handle or NULL; no `ctx`; `dk_ui_menu_open` means "show", not "open a handle" | `dk_ui_<noun>_open(ui, &h)` returning a status | [D] `imports/ui.toml` |
| `dk_ui_confirm`, `_choice`, `_choice_at`, `_toast`, `_tick`, `_menu_open`, `_message` | return **-1** on failure (seven, six if `_toast` is counted as a stub only: its `-1` comes from the stub when `core/ui` is absent) | `DK_E_*`, one meaning each | [D] `returns` lines of `ui.toml` |
| `dk_ui_menu_new`, `_view_open`, `_view_toggle`, `_text_input`, `_choice` | `const void *desc`, `const void *items` | typed descriptors | [D] |
| `dk_usb_bulk_*` (10), `dk_input_*` (3), `dk_dsp_link_*` (2), `dk_sdhc_large_*` (2) | mostly consistent (`open(ctx, &h)`). `dk_sdhc_large_ctl` and `dk_usb_bulk_state` return `u32` that is both a value and a status; `dk_dsp_link_set_tick` takes `u8 *cb` | typed callback; status folded | [D]; [O] error values not compared |

The plan says "the rules differ per surface and one coordinated break covers what loads from the card". This table says what that is: **the machines and fx builders** (18 calls, replaced by data), the **samples, sequencer and project** services, and the **system package's** `dk_files_*`, `dk_settings_*`, `dk_host_register`, `dk_module_ctx_*`, `dk_workbench_*`, `dk_service_declare_*`, `dk_record_add` and `dk_dsp_stats_*` (29). The resident core's 40 and the platform's 47 can get **new names** without a flash (if 4.9's wrapper idea holds), but not new arguments or errors.

## 7. What is not settled

- **[O]** The reader's real ColdFire size: only estimated from `shortcuts.dks` (1.1). Build it into one service in Phase 3.
- **[O]** The loader with a table-only module: `init` NULL is accepted by the packer and skipped by the loader by reading; no run (1.3).
- **[O]** The shipped packer must list the new tables as exports and derive `machines.param_rows`, `machines.page_rows`, `fx.param_rows` and `fx.send_rows` from them (the prototype kept the lines in `module.toml`); the export entries in 1.1 are calculated.
- **[O]** The measured `[uses]` of the new modules (`core.arena`, `machines.voice_cost`, `fx.cost`): not measured, no emulator run. The `init` that built the collection is gone, so `core.arena` should fall.
- **[O]** The shared crate's name and where the layout constants are generated (`sdk/decl`).
- **[O]** The semantic checks of 1.3 as one function over `Declaration`.
- **[O]** The filter's stock bind kind and the `word_values` index (section 4).
- **[O]** Whether a package `own` entry can wrap a resident row under a new name with no flash (section 6).
- **[O]** The destination list on each device for module parameters (finding 200 line 43).
- **[O]** The replay of the builder calls (`today.rs`) is copied from the sources, not run: the name and text check ties it to the packed old module, but a changed number would not be caught by it.
- Not read: the diff of #1058 and #1220 as a whole (it exceeds 300 files for #1220). Only the files named above were read from their heads.

To repeat the measurements: `prototypes/declaration/pack.sh DIR` (from the repository root; packs the old and new forms for every device), then `DECL_PROBE_DIR=DIR cargo test -p declaration-probe --test rows`.
