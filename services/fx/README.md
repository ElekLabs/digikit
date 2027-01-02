# fx service

A service of the digikit runtime for run-time effects: a module's effect gets its pages in the effect views (the track FX key, FUNC+FX, FUNC+MOD), its knobs and MIX are written to its row of the effect chain, its route
(master or send bus) is kept in the settings, and the knob values and send amounts of the effects are kept in the project's `.dkp` (never in a kit or project file of the firmware). The service owns the effect record kind, keeps the page lists of the three effect views and takes the hooks
of the effect pages. The design is in `docs/design/digikit-registry.md` ("Effect pages") and `docs/findings/61-fx-pages.md`, `64-fx-send-page.md`, `65-fx-routes.md`.

Layout (the template is `services/shortcuts`, see its README for the pattern):

```text
src/fx.rs         the owner `Fx`: the parts `Effects`, `DspRows`, `Sends`, `Knobs`, `Pages`, `ViewPages` and `RouteChange`, the collection of the module that loads and the guard memory (all private); made in place from zero bytes (`Fx::make_in`)
src/fx/load.rs      the one load and the one unload of an effect: `Fx` orders the parts, and a refused load gives back what it took through the verbs an unload uses
src/fx/provider.rs the parts of the contract over the owner: `Provider` (start, detach), `Ticker`, `Reentry`, `Describe`, `Records` (begin, commit, check, apply) and `DspPart`
src/effects.rs    `Effects`: who holds each effect row (`Row`: free, claimed by a module, or loaded with its `Effect`: module id, allowed routes, route it runs on). The one owner of "who owns row k"
src/dsp_rows.rs   `DspRows`: the words published to the DSP for each effect row; claim, release, clear. `dsp_rows/publish.rs` the steps of a row's words, `dsp_rows/check.rs` the section and table checks
src/dsp_guard.rs  the effect guard: the fault sites and the diagnostics (`FxGuard`)
src/knobs.rs      `Knobs`: the parameter rows (`knobs/lease.rs`), the kit hooks' view of a row (`seed.rs`), the tick that sends changed values (`tick.rs`), `kit_values.rs`, and the glyph table that `dks_knob` reads (`knob_glyphs.rs`). The knob values in the project: `knobs/module_values.rs` (the verbs of `Knobs`: `seed`, `project`, `save`; `kit_arrays.rs`: the kits' arrays).
src/project_part/ what the knob values and the send amounts share of fx's part of the project: `PartPass` (`part_pass.rs`: registration, reserve, what the project service and the stock loader told, as one `News`), `LastStockAct` (`stock_act.rs`), `Kept` (`kept.rs`: the values of one kind and what was told), over the pure rules `row_values.rs` (`RowValues`: which effect's values each row or cell holds; arrival, leaving, install, collect, reload), `part_entry.rs` and `part_bytes.rs` (the entry in the part and its format), `identity.rs` (the keys of an effect), `project_kits.rs` (where the kit objects are), `kits_loaded.rs` (the sets the loader hook and the copy hook fill) and `project_link.rs` (`ProjectLink`: the calls into the project service and the port's kit layout, and the note of its events)
src/pages.rs      `Pages`: the page rows (`publish`, `retract`)
src/page_plan.rs  which pages each effect view shows: a pure rule over the placed effects
src/view_pages.rs `ViewPages`: makes the page lists of the three live views equal to that rule (`view_pages/facts.rs`: where the views are; `firmware.rs`: the calls into `dks/src/views.rs`, which holds the port's addresses and the stock functions)
src/sends.rs      `Sends`: the send cells and amounts (`sends/send_cell.rs`: `lease`, `release`; `kit_amounts.rs`: `KitAmounts`, the Sound words; `live.rs`: the tick over the live kit; `project.rs`: `arrive`, `project`, `save`)
src/route.rs      the route of a record: `Route` (`dkdevice-model`'s) and `routes_of`, what the record's flags allow and default to
src/placement.rs  the question to the planner (`dkdevice_model::chain::Planner::route`): the route an effect gets from its record, the saved route and the send cells in use; the one rule of the route
src/route_choice.rs  `Choice`: what the FX ROUTING list asks of one effect row (its module, saved route, the routes it may be given now)
src/route_change.rs  `RouteChange`: the rows listed, the effect chosen, the routes offered and the reload a pick waits for (`request`, `poll`, `effect_gone`)
src/route_change/moves.rs `Moves`: what a project's install asks to move, and which effect goes next
src/parameter_store.rs  `ParameterStore`: the knobs of the modules' effects as parameters
src/route_view.rs the describe words of the effect rows (the MODULES reply): what another task may read of the routes
src/route_menu.rs `RouteMenu`: the popups of FX ROUTING (the list of the effects, the routes offered and the toasts), no state of its own, over `CoreApi` and the `Ui` trait;
                  `route_menu/menu_text.rs` the lines it shows, `route_menu/ui_bridge.rs` its calls into the service file's UI (ColdFire only), `route_menu/tests.rs` FakeCore and a fake UI
src/text_copy.rs  `copy_text` and `copy_cstr`: the two copies of the names and tab strings (loops, so the file needs no `memcpy` import)
src/records.rs    the free `validate`, the entry that `patchkit-tools records --problems` calls
src/declared/     a module's effects as the service takes them: `collection` (`Build`, what one module declared), `declare` (`Build::declare`: the collection from the entries the core gives, docs/design/parameter-table.md),
                  `builder` (the collection and its gate, given out by `Fx::builder()`), `lower` (to the effect records), `commit` (the commit, which declares the route flags and defaults), `row_wants` (`RowWants`: the rows a module's
                  effects take), `effect_rule` and `effect_record` (the rule for the effect records, shared by `Records::check` and `validate`)
src/image/        what the hooks and the owners read of the image, one file for each: `device_facts` (`DeviceFacts` and its lookup), `gen_device_facts` (generated from the device files by `patchkit gen`; do not edit),
                  `page_sizes` (sizes, record offsets, table versions), `bound_table` (the bound table of the effect pages: `bind_table`, `info`, `PageTable`, `RowTables`), `bound_table_words` (the word map `w`),
                  `effect_table` (`dynfx_info`, `dyndsp_info` through the core), `live_kit` (the live kit object), `send_layout` and `send_table` (the send cells: limits, routes, how many this image has),
                  `counts` (`DKRT_FX_COUNTS`), `hook_statics` (the `DKRT_FXP_*` statics and `Aligned16`)
src/slots.rs      docs only: the file fills no pointer slot (`patchkit-tools service-check` wants the file because the manifest has DSP `[[fill]]`s)
src/lib.rs        docs, `mod` and `pub use` only
dks/              the service file: `lib.rs` (the `service!` call), `hooks.rs` (the hooks, assembler), `ui.rs` (the FX ROUTING row of the DIGIKIT menu, `dk_module_menu_row`; its three callbacks hand an `Event` to the owner's `Reentry` queue, so a pick that arrives while the service is busy runs after it, and a full queue shows `BUSY: TRY AGAIN`). A pick saves the route in the open project (with no project, on the device; `placement::save`), queues the reload and shows its toast when the job ends (`RouteChange::poll` from the tick): `NAME: ROUTE`, or `NAME: ROUTE ON STOP` when the transport plays (the runtime then reloads the module at stop: `dkc_reload_when_possible`; no toast follows that reload), or `NAME: NO ROUTE FREE` (the load found no cell), or `NAME: RESTART TO APPLY`; the job is matched by its serial (`DkrtLive::serial`), and a wait ends when the effect is torn down by anything but that job (`RouteChange::effect_gone` from `detach`). Picking the saved route while its reload is queued, or while the effect has yet to move, shows `NAME: ROUTE PENDING`. While a live job runs a changed pick saves nothing and shows `BUSY: TRY AGAIN`. After a project is installed the same reload moves each effect whose setting differs from the route it runs on, one at a time, with the same toasts (`RouteChange::advance`, `Moves`; [digikit-project](../../docs/design/digikit-project.md) section 9, "Routes for each project"). A pick while the reload is deferred to the stop saves a changed route, calls `dkc_reload_when_possible` again (the runtime ignores it while the module is queued and marks it again when its queue gave up, so no second reload job starts) and shows `NAME: ROUTE ON STOP`. `gen_exports.rs` (generated: never edit); `dsp/*.s` is the effect dispatch of the DSP
tests/            host tests over `FakeCore`. `artifact_packed_effects.rs` is the contract of every module with an effect table, over its packed file (integration level: it reads `dist/`); `declared_commit.rs` (the collection, the lowering and the commit) and `declared_refusals.rs` (what `Build::declare` refuses). `contract.rs` is the shared suite (`service_contract!`) and nothing else; `fixture/` is what fx gives it (`mod.rs`: the four example effects and what the service
                  holds; `modules.rs`: what each declares; `device_image.rs`: the image and the words compared; `probe.rs`: what a test asks the owner). The own tests are named after what they check:
                  `page_rows.rs` (page row, codes, signed knob), `kit_defaults.rs` (the defaults and IDs the kit hooks read), `send_cells.rs` (route and amount words, the cell that comes back),
                  `refusals.rs` (a refused load leaves nothing), `parked_values.rs`, `glyphs.rs`, `send_amounts.rs`, `load_order.rs` (the order of the writes) and `route_answers.rs` (the planner's answer);
                  `records.rs` (apply, tick, detach, check, DSP steps), `bound_table.rs` and `effect_record_checks.rs` (the image table, the record
                  rule), `row_wants.rs` (`RowWants`), `guard.rs` (diagnostics, table check, attribute, section check), `file.rs` (the file's code over the owner cell)

## Owns

The effect rows (who holds each, with its module id, allowed routes and running route), the words published to the DSP row, the knobs' parameter rows and which effect's values each row holds, the page rows and the page lists of the effect views,
the send cells and amounts, the route change in progress, and the collection of the module that loads. The setting `fx/route/<id>`, and the amounts of each kit (`fx/send/<id>` is only read).

## Offers

The effect record kind (`Records`; a module declares its effects in tables, so there is no export of its own), the FX ROUTING row of the DIGIKIT menu,
and the describe words of the effect rows (`Describe`).

## Limits

`MAX_FX` effect rows, the page rows and send cells of the device (`[fx]` of its device file: `slots`, `send_cells`), 16 send amounts for each effect (the DSP row's four words), the pool `send_slots` of the ledger.

## Firmware

The eight hooks of the effect pages, three of them the kit hooks (assembler in `dks/src/hooks.rs`; the sites come from the port files), the three effect views and their page lists (`dks/src/views.rs`; finding 241), the kit object's layout and the page numbers of the device facts (`image/gen_device_facts.rs`).

## Needs

the `project` service (a hard need: `dk_project_part_register`, `_reserve`, `_bytes` and `_splice`; `project.dks` loads before `fx.dks` and a reload of it reloads fx, which registers again; a card with `fx.dks` and no `project.dks` refuses fx and names the project service), `core/rows` (`rows_info` and the two blocks of parameter rows), the DSP loader's effect rows, the settings and the ledger pool of the runtime, and `dkdevice-model` for the one rule of the route (`placement.rs`).

State: the owner holds what is private to it, in parts that import neither each other nor `Fx` (they share the types of `effects.rs` and `image/`, and `Fx` calls them in order): the rows
(`Effects`: who holds each, its module id, route and allowed routes; `DspRows`: the words published to the DSP), the knobs, the send cells, the page strings, the route change in progress, the
collection and its gate, and what the guard has logged. Only what something outside the owner reads by symbol is a named static, written only by the part that owns it:

| Static | File | Writer | Reader |
| --- | --- | --- | --- |
| `DKRT_FXP_TAB`, `DKRT_FXP_ROWS`, `DKRT_FXP_EMPTY` | `src/image/hook_statics.rs` | `Pages`, and `PageTable` for the table (`bind`, `unbind`) | the assembler of the eight hooks (`dks/src/hooks.rs`) |
| `DKRT_FXP_IDS`, `DKRT_FXP_DEFS` | `src/image/hook_statics.rs` | `Knobs` | the kit hooks |
| `DKRT_FXP_KITS` | `src/image/hook_statics.rs` | the loader hook (bit `k`: the stock loader ran in place on kit `k`) | `PartPass` (`kits_loaded::take`, which also clears it) |
| `DKRT_FXP_FILE_KITS` | `src/image/hook_statics.rs` | the assignment and copy hooks (bit `k`: a kit from a file was written into kit `k`) | `PartPass` (`kits_loaded::take_copied`, which also clears it) |
| `DKRT_FXP_NINIT` | `src/image/hook_statics.rs` | the initialiser hook | `PartPass` |
| `DKRT_FXP_SEND_ROW`, `DKRT_FXP_NSOUND` | `src/image/hook_statics.rs` | `Sends` and the hook | the page descriptor and sound load hooks |
| the other `DKRT_FXP_*` counters and cells | `src/image/hook_statics.rs` | the hooks | the device tests |
| the glyph table | `src/knobs/knob_glyphs.rs` | `Knobs` | `dks_knob` (`glyph_entry`) |
| `VIEW` | `src/route_view.rs` | `RouteView::publish` | `Describe` (the MODULES handler's task) |
| `DKRT_FX_COUNTS` | `src/image/counts.rs` | `Knobs`, `Sends`, `Pages` (one field each) | the device tests `fx-pages-ui`, the shot module's link test and `fx-track-route`: the link counters, the restores of the send amounts, the owner of each page and the values of row 0 |

The firmware, the DSP and the hooks read the page rows by address, so they are fixed, named objects (not an instance block that `start` could place elsewhere). The strings the
page and parameter rows point at (`Pages`, `Knobs`, `Sends`) are fields of the owner: they live in the file's cell, which does not move while the service runs.

How it works:

- **The views.** A send effect has its amount under the track FX key (one send page) and its knobs under FUNC+FX after CHO; a master effect has its knobs after EXT MIX under FUNC+MOD. A view shows at most 8 pages; a page past that is left out and the effect still runs. `Fx` asks `ViewPages` to make the lists right after a load, before the page row of an effect that left is retracted, once per UI pass (a main screen built after the load) and with the stock lists when the file stops. Finding 241 has the firmware facts and why no buffer is ever freed.

- `Fx::start` is the file's `init` step before the hooks are installed: it binds the table of the effect pages (`PageTable::bind`: the generated device facts of the core's device, `facts.rs` and `tables.rs` written by `patchkit gen` from the device files' `[fx]`, and the two blocks of `rows_info` that `core/rows` reserved) or refuses the file with `E_NO_REGISTRY` (no `rows_info`, no block, a block with too few rows, a device without facts). A file that
  starts has a table.
- A module declares its effects in tables. `Records::commit` fills the collection from the entries the core gives, lowers it to `EFFECT` records and declares the route flags and defaults of the effect's
  DSP row; `check` runs the rule (`declared::effects`) over the block; `apply` loads the effect of one record (`Fx::load_effect`: the parameter rows, the send cell, then the page row and the views' lists).
- `Provider::detach` is the teardown of an effect module, whatever route it runs on: page row, view entries and send cell go back (the kit hooks keep the parked row's ID and defaults until an install forgets it or another effect takes the row) (the `DspPart::clear` before it frees the DSP row).
  `can_stop` keeps its default: the service never holds up a reload. `Provider::can_leave` answers no: the service holds the effect values of the kits until they are kept with the project, so it does not leave with its last effect. The route and the send amounts are settings keyed by the module id, so the next load of the module gets them back; the
  knob values and send amounts stay in the kits.
- The service has no Query part and no `dk_service_query_v1` export: the menu no longer asks which routes fit, because the service shows the choices itself (`route_menu/`).

Describe (the MODULES reply): `Describe::describe` (`route_view::describe`) gives one word for each effect row of module record `who` - 1 that has a page, in row order: the row (bits 0 to 7), then four bits
each of the route it runs on, the route the settings give it now, the routes its record allows and its default (1 master, 2 send). It has no object and runs on the MODULES command handler's task outside
the owner: it reads the published table `VIEW` (the row's owner, route, allowed and default: copied in one masked section, so a task switch cannot tear a word) and one settings value (`fx/route/<id>`, a
byte of the settings record, which the UI task writes on a pick); the longest read is the four rows and four settings reads of the table. A module with no effect row gives no word, so no section. This replaces the
`dkrt_fx` bridge (`fx_entry`; the export `dk_fx_routes_entry` is gone, and `dkrt_fx` answers `E_NOT_FOUND`).

Parameter rows (Phase 2 lane B): the service opens the platform tables `fx_param_rows` (the effects' knob rows) and `send_param_rows` (the send knobs' rows) in `bind`
(`image::open_rows`, inside `start_in`; each part keeps its table) and writes a row only through the table (`lower_fx_param_row`, `lower_send_param_row`, `RowTable::add_at` with the effect's module as consumer); the
registry row of core/rows is the table's second column, so it is written and vacated with the table row. The pools `param_rows` and `send_rows` take their limit from the capacity of those tables
(`table:fx_param_rows`, `table:send_param_rows`). The page and kit-tail data are not tables (decision K).

Measured claims: `declared::RowWants::of` counts from the collection the rows a module's effects take (the knobs of each page and one MIX row; one send row for each effect with a page that may run
on a send bus). The `DECLARE` pass of the commit logs them as `MODULE_FX_ROWS`; `module:check` writes them as `"fx.param_rows"` and `"fx.send_rows"` in `[uses]`, the packer claims them in the
header, and the ledger refuses a shortage before the load. The lease at apply time stays as the backstop.

## The knob values (design: docs/design/digikit-project.md section 9)

The values of an effect's knobs are in the kits' RAM arrays (all 129 kits: the 128 of the project and the scratch kit) and, for the saved state, in fx's part of the project (tag 3 of the `.dkp`): for each effect identity (the 32-bit FNV-1a of `<module id>:<effect id>`) its defaults and the kits that differ from them. `RowValues` is the one owner of which effect's values a row holds; `Knobs` gives it the kits (`KitArrays`) and the part (`ProjectWindow`). The send amounts use the same rules, with a send cell as the row ([below](#the-send-amounts)).

- **Registration.** The file's `init` registers the part once (`PartPass::register`, `dk_project_part_register`; it makes `installed` due), and a refusal refuses the start (`FX_PART` reason 4). Whenever the number of placed effects changes, the pass tells the project service the reserve with `dk_project_part_reserve`: one full entry (2326 bytes) for each placed effect and one for each send effect, plus the version byte. A change of the reserve makes nothing due, so it never installs the part's bytes over unsaved values.
- **An effect arrives** (`Fx::load_effect` calls `Knobs::seed`, and `Sends::arrive` for a send effect): the same identity as the row held: its values stay, and a knob the module did not have before gets its default in every kit. Another identity: the row's values are folded into the part under their own key, then the arriving effect's saved values (else its defaults) go into all 129 kits. A fold the part cannot take drops the values with a log event (`FX_PART` reason 1 or 2) and the toast `FX DATA NOT KEPT: NAME`, once for each row until its state changes (a save that works, an effect that arrives). **An effect leaves** (`release`): its values stay in the row's words of the kits (a kit clear or copy follows the row), and the kit hooks keep its ID and defaults until an install forgets the row. That holds for an effect whose move to the send bus was refused for want of a cell: it is not loaded, the project keeps it in its module list, and the values return with it when the project service loads it again.
- **Events of the project service** are only noted by `part_event` and worked off at the next pass: `installed` (a load, restart, clear or new project made an image current) gives every placed effect its saved values in all kits and drops the set of loaded kits; `before_freeze` (the project service asks in the first pass that sees a stock save) folds the values of every row into the part, those of the placed effects of both kinds (knob values and send amounts) before those of the effects that left, so a parked entry never takes the room reserved for a placed one; when the stock loader ran on kits since the pass before, another project's kits are in place: nothing is folded, the part keeps what it has (`FX_PART` reason 5, the toast `FX DATA NOT SAVED`). A part that is malformed or newer than this code is kept as it is, the kits get the defaults, and the user is told once until a save or an install reads it (`FX_PART` reason 3, `PROJECT DATA IGNORED`). An event that comes while the kits cannot be reached (the firmware has made no project) stays noted until a pass can work it off. When the file goes (`Provider::stop`: a reload of fx, or of the project service, which takes fx down first) the values of every row, placed or parked, are folded into the part first, so the next start finds them.
- **The stock loader** (the hook `fx_array.load`) runs in place on a kit at a project decode, Reload kit, Reload pattern and the undo of a paste. It writes none of our words; the hook only sets bit `k` of `DKRT_FXP_KITS` (the kit from the array's address, the kit layout of the port anchors `cf.project.value.kit_base`, `kit_stride`, `project_ptr`), and the next pass gives kit `k` its saved values, before `before_freeze` in the same pass. At a project decode all bits are set; the install that follows writes all kits and drops the set, so no kit keeps a value of the project that was open before. A load that runs after the install marks its kit again and is worked off against the new image. The work in one pass is bounded by the placed rows (at most three) times the marked kits (at most 129). The initialiser hook (`fx_array.init_exit`) gives a new or cleared kit the defaults of the placed effects.
- **Nothing of ours reaches a stock record**: the saver is not hooked, the spare halfwords of the kit records are not written, and the mark is gone. DT2 keeps its 24th value at array index 70 (the stock saver writes index 24 to a stock field).

## Knob words and smoothing

- **One transfer a row.** `Knobs` writes words 4 to 13 of a row (p0 to p7, the control word, MIX) with one `link_set_run` (`src/knobs/row_words.rs`), after a change of any of them. The DSP copies the transfer in the block tail, after the effects ran, so a block reads all the old words or all the new ones. A new kit reaches the DSP in one UI pass for each row.
- **Smoother** (`dks/dsp/fx-smooth.inc`, the one owner of the values a module and the blends get): one pole each block, 22 ms (`sdk/dsp/util/smooth.inc`), exact arrival. MIX ramps over the samples of the block, on the master and on the send return.
- **Control word** (`src/knobs/row_controls.rs`): the stepped knobs (`DK_PARAM_STEPPED`) and the number of the row's last jump. A new number (an effect arrives, another live kit, an installed project, a loaded or copied kit) makes every word take its target at once. So does the first block that a row runs.

## The send amounts (design: docs/design/digikit-project.md section 9, "Send amounts for each kit")

Each kit has its own amount of each send effect for each track, in the high byte of a halfword of the track's Sound object. A turn changes the live kit only; the DSP row gets the live kit's amounts. `fx/send/<module id>` (device, 16 bytes) is only read: it is what a project with no amounts of its own gets.

- **Saved.** One entry for each send effect (key: the FNV-1a of `<module id>:<effect id>:send`), for each effect whose amounts a cell holds, placed or left (routed to the master, unloaded), written at a save and when the file stops, also when no kit differs. The 16 amounts of a kit are its 8 words; the entry's defaults are the values most kits have. It takes the same reserve as a knob entry (2326 bytes).
- **Project.** `installed` gives every kit its amounts, unless the stock initialiser was the last thing to run on the kits (a new or cleared project): then the words in RAM stay. A kit the loader ran on (Reload kit, Reload pattern) gets its saved amounts.
- **Live kit.** After the sound loader has been still for four passes, the live kit gets the amounts it had (a preset load keeps the track's amount). A Load Kit from the +Drive gives the kit it went into the device's amounts. A clear and an undo are only the words in RAM. What a load still owes belongs to the kit it was noted for: it is written there at a pattern change, before an arrival folds the cell and before a save.
- **Left effects.** A cell keeps the amounts of an effect that left until another effect arrives in it. The kits stay their truth: loads, kit changes and saves treat them as those of a placed effect.
- **Kits from a file.** A kit from the +Drive or SysEx holds no amounts. The hook at the end of the stock assignment (`fxp_assign`) marks the kit it wrote, which is the live kit of that moment, and the next pass gives it the device's amounts, whichever kit is live then. KIT MANAGER, LOAD TO EMPTY also copies the loaded kit into the kits of the empty patterns without the assignment; the hook on that copy (`fxp_copy`) marks each of them.

