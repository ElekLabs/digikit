# fx service

A service of the digikit runtime for run-time effects: a module's effect gets a page after CHO in the FX view, its knobs and MIX are written to its row of the effect chain, its route
(master or send bus) and send amounts are kept in the settings, and the kit values of the effect are saved with the kit. The service owns the effect record kind and takes nine hooks
of the effect pages. The design is in `docs/design/digikit-registry.md` ("Effect pages") and `docs/findings/61-fx-pages.md`, `64-fx-send-page.md`, `65-fx-routes.md`.

Layout (the template is `services/shortcuts`, see its README for the pattern):

```text
src/fx.rs         the owner `Fx`: `Effects`, `DspRows`, the builder collection, the guard memory and the routing steps' state (all private); made in place from zero bytes (`Fx::make_in`)
src/fx/provider.rs the parts of the contract over the owner: `Provider` (start, detach), `Ticker`, `Reentry`, `Describe`, `Records` (begin, commit, check, apply) and `DspPart`
src/records.rs    the free `validate`, the entry that `patchkit records --check` calls
src/declared/     the builder calls (`dk_fx_add`, `dk_fx_add_page`, `dk_fx_page_add_param`, `dk_fx_set_routes`, `dk_fx_set_mix`): `collection` (what one module's `init` declared), `builder` (the collection and
                  the gate, given out by `Fx::builder()`), `lowering` (to the effect records), `commit` (the commit, which declares the route flags and defaults), `row_wants` (the rows a module's
                  effects take), `effect_rule` and `effect_record` (the rule for the effect records, shared by `Records::check` and `validate`)
src/effects.rs    `Effects`: who holds each effect row (`Row`: free, claimed by a module, or loaded with its `Effect`: module id, allowed routes, route it runs on). The one owner of "who owns row k"
src/dsp_rows/     the effect rows of the DSP loader: `dsp_rows` (`DspRows`: the words published for each row; claim, release, clear), `publish` (the steps of a row's words), `check` (the section and table checks), `dynfx` (the image's effect table)
src/dsp_guard.rs  the effect guard: the fault sites and the diagnostics (`FxGuard`)
src/knobs/        the knobs: the tick that sends changed values, the parameter rows, the kit's values and the glyphs of the knobs
src/pages/        the page rows and the list of the FX view: `pages` (apply and remove an effect's page), `effect_list`
src/sends/        the send cells and amounts: cells, settings, the tick over the 16 Sound objects (`DKRT_FXS`)
src/route_choice.rs, route.rs, route_view.rs   what the route menu asks of an effect row, the route type, and the describe words of the effect rows (the MODULES reply)
src/route_menu/   FX ROUTING: the SETTINGS list of the effects, the routes offered and what a pick does, over `CoreApi` and the `Ui` trait (`route_menu/tests.rs`: FakeCore and a fake UI)
src/image/        the device facts, the generated tables (`tables.rs`), the word map and sizes, the hook statics (`DKRT_FXP_*`) and the state the hooks and the parts share (`DKRT_FXP`)
src/slots.rs      docs only: the file fills no pointer slot (`patchkit service-check` wants the file because the manifest has DSP `[[fill]]`s)
src/lib.rs        docs, `mod` only
dks/              the service file: `lib.rs` (the `service!` call), `hooks.rs` (the nine hooks, assembler), `exports.rs` (the builder exports, which reach the owner), `ui.rs` (the FX ROUTING row; its three callbacks hand an `Event` to the owner's `Reentry` queue, so a pick that arrives while the service is busy runs after it, and a full queue shows `BUSY: TRY AGAIN`). A pick saves the route, queues the reload and shows its toast when the job ends (`Routing::poll_job` from the tick): `NAME: ROUTE`, or `NAME: ROUTE ON STOP` when the transport plays (the runtime then reloads the module at stop: `dkc_reload_when_possible`; no toast follows that reload), or `NAME: RESTART TO APPLY`; the job is matched by its serial (`DkrtLive::serial`), and a wait ends when the effect is torn down by anything but that job (`Routing::effect_gone` from `detach`). Picking the saved route while its reload is queued shows `NAME: ROUTE PENDING`. A pick while the reload is deferred to the stop saves a changed route, calls `dkc_reload_when_possible` again (the runtime ignores it while the module is queued and marks it again when its queue gave up, so no second reload job starts) and shows `NAME: ROUTE ON STOP`. `gen_exports.rs` (generated: never edit); `dsp/*.s` is the effect dispatch of the DSP
tests/            host tests over `FakeCore`: `contract.rs` (the shared suite through `provider_contract`, and the cases of reload and park), `records.rs` (apply, tick, detach, check,
                  DSP steps), `builder.rs` (the collection, the lowering and the commit), `table.rs` and `fxpage_checks.rs` (the image table, the record
                  rule), `guard.rs` (diagnostics, table check, attribute, section check), `file.rs` (the file's code over the owner cell); `stubs/` (the `dkc_*` imports as host functions)
```

State: the owner holds what is private to it: the rows (`Effects`: who holds each, its module id, route and allowed routes; `DspRows`: the words published to the DSP), the builder's collection and
gate, what the guard has logged. The other tables are named statics in the concept file that owns them, written only through that concept's functions, because something outside the service reads
them by symbol (each asks `Effects` for the owner of a row and keeps none of its own):

| Static | File | Reader |
| --- | --- | --- |
| `DKRT_FXP` | `src/image/fxp_state.rs` | the device tests `fx-kit-persist` and the shot module's link test (`sent`, `errors`, `seeds`) |
| `DKRT_FXS` | `src/sends/sends.rs` | the device test `fx-track-route` (`allow`, `dflt`) |
| `DKRT_FXP_TAB`, `DKRT_FXP_ROWS`, `DKRT_FXP_LIST_BUF`, `DKRT_FXP_COUNT`, `DKRT_FXP_IDS`, `DKRT_FXP_DEFS`, `DKRT_FXP_*` counters and cells | `src/image/symbols.rs` | the assembler of the nine hooks (`dks/src/hooks.rs`) |

`DKRT_FXP` and `DKRT_FXS` hold more than the counters the device tests read: the strings (`tab`, `title`, `name`, `short`, the `rep_*` placeholders) that the page and parameter rows
of the firmware's tables point at, and the values the tick and the nine assembler hooks reach by symbol with no owner object in hand. The firmware, the DSP and the hooks read them by
address, so the address must be one fixed, named object (not an instance block that `start` could place elsewhere). The effect rows (`Effects`, `DspRows`) have no reader outside the
service: the DSP is told their words through the link, so they are the owner's private data, with the builder's collection and gate and the guard's log.

`DKRT_FXP_FW` is the other way: two words of the hooks' assembler (the stock page list of the FX view and the `moveq` of its builder, resolved by the port file) that `Fx::start` copies into
`DKRT_FXP_TAB` (`image::firmware`). A host build has none.

How it works:

- `Fx::start` is the file's `init` step before the hooks are installed: it binds the table of the effect pages (`image::bind`: the generated device facts of the core's device, `facts.rs` and `tables.rs` written by `patchkit gen` from the device files' `[fx]`, and the two blocks of `rows_info` that `core/rows` reserved) or refuses the file with `E_NO_REGISTRY` (no `rows_info`, no block, a block with too few rows, a device without facts). A file that
  starts has a table, so the resident query reads it without a core (`sends::bound_slots`).
- A module's `init` calls the builder exports; they reach the owner through `DK_SVC_OWNER.with` and fill its `Builder`. With no owner (before `init` or after `fini`) an export that
  opens a handle returns null and a setter does nothing. `Records::commit` checks and lowers the collection to `EFFECT` records and declares the route flags and defaults of the effect's
  DSP row; `check` runs the rule (`declared::effects`) over the block; `apply` writes the page, parameter rows and list entry of one record.
- `Provider::detach` is the teardown of an effect module, whatever route it runs on: page, list entry, send cell and defaults go back (the `DspPart::clear` before it frees the DSP row).
  `can_stop` keeps its default: the service never holds up a reload. The route and the send amounts are settings keyed by the module id, so the next load of the module gets them back; the
  knob values stay in the kit's array.
- The service has no Query part and no `dk_service_query_v1` export: the menu no longer asks which routes fit, because the service shows the choices itself (`route_menu/`).

Describe (the MODULES reply): `Describe::describe` (`route_view::describe`) gives one word for each effect row of module record `who` - 1 that has a page, in row order: the row (bits 0 to 7), then four bits
each of the route it runs on, the route the settings give it now, the routes its record allows and its default (1 master, 2 send). It has no object and runs on the MODULES command handler's task outside
the owner: it reads the tables of the service by name (`DKRT_FXP` page owner, `DKRT_FXS` route, allowed and default: one byte each, so a task switch cannot tear a word) and one settings value (`fx/route/<id>`, a
byte of the settings record, which the UI task writes on a pick); the longest read is the four rows and four settings reads of the table. A module with no effect row gives no word, so no section. This replaces the
`dkrt_fx` bridge (`fx_entry`; the export `dk_fx_routes_entry` is gone, and `dkrt_fx` answers `E_NOT_FOUND`).

Parameter rows (Phase 2 lane B): the service opens the platform tables `fx_param_rows` (the effects' knob rows) and `send_param_rows` (the send knobs' rows) in `bind`
(`image::bind_rows`, inside `start_in`) and writes a row only through the table (`lower_fx_param_row`, `lower_send_param_row`, `RowTable::add_at` with the effect's module as consumer); the
registry row of core/rows is the table's second column, so it is written and vacated with the table row. The pools `param_rows` and `send_rows` take their limit from the capacity of those tables
(`table:fx_param_rows`, `table:send_param_rows`). The page, list and kit-tail data are not tables (decision K).

Measured claims: `declared::RowWants::of` counts from the builder calls the rows a module's effects take (the knobs of each page and one MIX row; one send row for each effect with a page that may run
on a send bus). The `DECLARE` pass of the commit logs them as `MODULE_FX_ROWS`; `module:check` writes them as `"fx.param_rows"` and `"fx.send_rows"` in `[uses]`, the packer claims them in the
header, and the ledger refuses a shortage before the load. The lease at apply time stays as the backstop.
