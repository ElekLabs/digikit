# digikit SDK

The SDK is the stable interface between content modules and the digikit runtime.
It does not depend on the device. Device differences live in the `core/*` adapters
and the device profiles (`devices/*.toml`).

## Layout

| Path | What | Edit |
| --- | --- | --- |
| `decl/` | The contract spec, one TOML file per concern (below): the runtime version, the imports with their `service`, `since` and `context`, machine and effect layouts, log kinds, protocol numbers, limits, settings. | yes |
| `include/dk/core/` | The module contract: `<dk/core/module.h>` (`dk_module_def`, `dk_module_ctx` and the prototypes of every import), `<dk/core/log.h>`, `<dk/core/mem.h>`, `<dk/core/time.h>` (the runtime services), `<dk/core/trace.h>` (trace marks), `<dk/core/bytes.h>` (big-endian 32-bit access, header only), `<dk/core/text.h>` (bounded text: length, copy, equal, append, concatenate, number text, truncation, size and time text), `<dk/core/path.h>` (join, parent, leaf) and `<dk/core/status.h>` (the `DK_E_*` status codes; generated, do not edit). No device access. | `module.h`, `log.h`, `mem.h`, `time.h`, `trace.h`, `bytes.h`, `text.h`, `path.h` yes; `status.h` no |
| `include/dk/platform/` | What the device provides, one header per service group: `ui.h` (menus, lists and dialogs on the screen), `parameters.h` (find, read and set any parameter of a loaded module), `settings.h`, `files.h` (file listing and writing), `io.h`, `job.h` (background jobs), `hash32.h`, `usb_bulk.h`, `intro.h`, `data.h`. | yes |
| `include/dk/page/` | Pages: `page.h` (the frame and event of a canvas page, the page flags). | yes |
| `include/dk/ui/` | The design system in tiers: `metrics/`, `widgets/`, `components/`, `layout/`, `screens/`, `stock/`, and `dk/ui/ui.h` including them (docs/design/design-system.md). | yes |
| `include/dk/chooser/` | The slot list chooser (`chooser.h`) and the declarations of its pure functions of row sort order, pool row text and INFO lines (`logic.h`; the row order is the system package's, `runtime/apps/ui-components/src/row_sort.c`; the texts are linked into the module, `sdk/src/sample/slot_text.c` and `sdk/src/chooser/file_info.c`). | yes |
| `include/dk/settings/` | `page.h`: a saved settings page from a table of fields (bool, int, enum). | yes |
| `include/dk/sample/` | Sample components: `pool.h` (per-module stereo sample pool), `view.h` (the PLAY mark; the waveform is `dk/ui/components/waveform.h`, linked into the module from `src/sample/`) and `picker.h` (on-device sample picker for a 16-entry pool). | yes |
| `include/dk/<surface>/gen/` | C layouts and constants generated from `sdk/decl`, in the folder of the surface they belong to: the prototypes of a service's imports (`ui/gen/imports.h`), `machines/gen/machine.h`, `fx/gen/fx.h`, `page/gen/page_consts.h`, `sample/gen/sample.h` (the word layout of a sample pool entry). | no |
| `include/dk/shared/` | What serves no single surface, all generated: `imports.h` (includes every service's prototypes), `handles.h`, `keys.h`, `limits.h`, `records.h`, `log_kinds.h`. | no |
| `include/dk/runtime/` | The runtime surface: `query.h` (the query table of a workbench page) and `wire.h` (protobuf wire helpers of its codecs), with the generated imports of the runtime in `gen/`. | yes |
| `src/` | Compiled SDK sources, in the folders of `include/dk/`: `chooser/chooser.c`, `sample/picker.c`, `settings/field.c`, `settings/page.c`. The packer builds them into one SDK library and links the functions a module calls (`--gc-sections` drops the rest); a module does not list them in its `module.toml`. | yes |
| `dsp/` | SHARC+ code by concept (`osc/`, `filter/`, `dynamics/`, `delay/`, `util/`, `sample/`). See [dsp/README.md](dsp/README.md). `dsp/contract/` is on the SHARC+ include path and holds the call convention (`call.inc`), the includes generated from `sdk/decl` (`dk_fx.inc`, `dk_machine.inc`, `dk_sample_pool.inc`) and the hand-written `dk_trace.inc` (see Tracing). | yes |
| `templates/` | Module templates for `mise run module:new`: `machine/`, `fx/`, `tool/`, `lfo-shape/`, `service/`. | yes |
| `tests/` | Host C tests, in the folders of `include/dk/` (`sdk:test-host`). | yes |
| `../runtime/core/vectors/` | Fit and settings expected results shared by the Rust, Python and web tests. They belong to the runtime, not to the SDK. | no |

### Where a new thing goes

Include direction: `core` <- `platform` <- components (`page`, `machine`, `fx`, `chooser`, `sample`, `settings`). A component may include
another component, without cycles.

- `core/` is the module contract: entry point, status, log, small helpers. No device access.
- `platform/` is the only layer that declares imports. A component never declares an import: it calls `platform/`.
- A new concept is a new component folder in `include/dk/`, with `src/<concept>/` for compiled code, `tests/<concept>/` for its host
  test and `dsp/<concept>/` for SHARC+ code. If it needs the device, its imports go in `platform/<name>.h`.
- Generated files go in `include/dk/shared/`, `include/dk/<surface>/gen/`, `dsp/contract/` and `include/dk/core/status.h` only.
- Names: functions `dk_<area>_<verb>`, types `dk_<thing>`, constants `DK_<AREA>_<NAME>`.

`patchkit gen` writes every generated file. `patchkit gen --check` fails when one is stale
(`mise run gen:modules -- --check`).

`pnpm nx:pilot run sdk:test-host` compiles the machine and effect fixture
declarations with the host `cc` compiler and checks their public-header records:
machine parameter units, effect parameter values, DSP symbols and routing.
It needs no firmware or DSP toolchain. Each shipped module still owns its device
conformance checks; this fast SDK check does not replace them.

## The contract spec: `decl/`

A table of the contract lives in exactly one file; `patchkit gen` reads the folder through one loader (`packages/patchkit/src/sdkgen/decl.rs`), and each other tool
reads it through its language's one reader (TypeScript: `packages/runtime-abi/src/sdk-decl.ts`; Python: `tools/patchkit/pk_sdk_decl.py`).

| File | Tables |
| --- | --- |
| `version.toml` | `[runtime]`: the release version and the version floors (the release tooling writes `version`). |
| `runtime.toml` | `[load]`, `[format]`, `[spans]`. |
| `services.toml` | `[[core_table]]`, `[[core_pool]]`. |
| `services/<name>.toml` | the `[[service]]` row of one service. `patchkit gen` writes the file of each service with a manifest (and the rows' callback order); the file of a service with none (`svc-test`) is written by hand. A device record that tests the service lists its file in `sources`. |
| `records.toml`, `keys.toml`, `limits.toml`, `settings.toml` | the table of that name. |
| `log.toml` | `[log]`: the flags word of a log event (error and keep bits, level and source shift and mask). The kinds are not here: they are the messages of `sdk/proto/dk/log/*.proto` (below). |
| `machine.toml`, `fx.toml`, `sample.toml`, `page.toml`, `dsp.toml` | the contract of that surface. |
| `imports/<provider>.toml` | the `[[import]]` entries of one provider (the `service` of the entry; `helpers.toml` for the compiler helpers). |
| `imports/<call>.toml` | one `[[import]]`: the form of a new call ([add a call](#add-a-call)). |
| `imports/handles.toml` | `[handle]`: the handle types, services, contexts and callback typedefs. |
| `imports/order.toml` | `order = [...]`: the recorded part of the order of the runtime's own import tables. An import that is not listed follows the list, by name. Do not add a new call here: see [Add a call](#add-a-call). |
| `protocol/<part>.toml` | one part of `[protocol]`: `version`, `limits`, `commands`, `ranges`, `service`, `bulk`, `status`, `caps`. |

### The log events

The kinds of the runtime's log events are `.proto` files, `sdk/proto/dk/log/*.proto` (plan: [typed log events](../docs/plans/typed-log-events.md)): one message for each kind, its number in `option (dk.log_id)`, its arguments as fields (`uint32`, `int32`, `bool` or an enum), and `//` comments above it as its documentation. A ring record has five words: a field takes a word, and fields with `(dk.bits) = N` share one (low bit first, in declaration order; the word is named by its fields joined with `_`). `GuardKind` is the table of `MACHINE_FAULT`'s guard kinds and any other enum is a set of constants of the Rust `logk` module. A retired number goes into `reserved` in `reserved.proto`; `ids.baseline` lists every kind with its number and a new kind is appended to it (the loader refuses a deleted, renumbered or renamed kind). `dkdecl` reads the files and `patchkit gen` writes `log_kinds.h`, `logk.rs`, `gen_proto/log.ts` and `dklog_kinds.py` from them; it refuses a sixth word, a repeated id, an id that is skipped and not reserved, and an enum value that does not fit its bits. A new kind is a message with the next number plus a line in `ids.baseline`: `mise run gen:modules`, expected: the four files change by that kind. The send and read sides still take positional words (typed senders and TypeScript argument types follow in phases 2 to 4 of the plan).

A branch that adds a kind to `log.toml`'s `[[log.kind]]` carries it across with `node tools/devtools/log-toml-to-proto.mjs --from <its log.toml> --out <dir>` (removed with `sdk-split`, 2026-12-24).

### Moving a branch that edits the old `sdk/sdk.toml`

`patchkit sdk-split` converts an `sdk.toml` to the folder, the same way every time (a file already as written is left alone). The command is removed on **2026-12-24**.

```text
patchkit sdk-split --from <your sdk.toml> --to <dir>     # a contract as files; expected: "N file(s) written"
git show $(git merge-base HEAD origin/main):sdk/sdk.toml > /tmp/base-sdk.toml   # the file your branch started from
patchkit sdk-split --from /tmp/base-sdk.toml --to /tmp/base-decl
git diff --no-index /tmp/base-decl /tmp/new-decl | git apply --directory=sdk/decl -p2   # your hunks, per file (new-decl: your file split above)
```

With no arguments it converts `sdk/sdk.toml` in place and removes it.

## Add a call

Edit two places: the declaration of the call, and its function (with its tests). `patchkit gen` writes the rest.

1. Make the file `sdk/decl/imports/<name of the call>.toml` with one `[[import]]`. Give `name`, `service`, `since`, `context`, `sig` and `doc`, with `params` and `returns`. One file for each new call: two branches that add a line at the end of one file get a conflict.
2. Write the function and its test.
3. Run `mise run gen:modules`. It writes the C declaration, the Rust function types, the name tables and, for a call of the runtime, the row of the import table.

What the declaration also needs depends on where the function is:

| The function is | `since` | Also in the declaration | You write |
| --- | --- | --- | --- |
| in the runtime package | `"next"` | `at = "<module>"`: the module below `package` of `runtime/core/src/rs` that has the function, for example `parameters::calls`. The function is `pub`, has the name of the call and is in a module that `package/imports.rs` can see. | the function |
| in a service file | the version of the service | `provided = true` | the `build::*` function, or the function that `wrapper` names |
| in the resident core | `"next"` | `at = "resident"` | the function, its field in `ImportRows` and a new `RESIDENT_MINOR`. A flash is necessary. |

`since = "next"` means that the call is not in a release. It counts as the version in `version.toml`, so you do not edit that file. `nx release version` of the group `runtime` writes the new number in its place ([releasing](../docs/RELEASING.md)). A runtime or a service file without the call refuses a module that uses it, with `E_IMPORT` and the name of the call. A new call of a service also needs a new version of the service: `node tools/nx/service-versions.mjs` says which.

Do not add the name to `imports/order.toml`. A module binds a call by its name, so the place of the name has no effect on a module. Thus two branches that each add a call merge without a conflict. ### Optional calls

An optional call (`requires`) is not a two-place change, and you cannot add one safely with only an upload. The resident core gives these calls to the system package by position, in an array at the start of `LinkRows`. One more entry moves all the fields after it: an older package on a newer core passes the version checks and reads wrong addresses. So an added, removed or moved optional call needs:

1. a new `RESIDENT_MAJOR` in `runtime/core/abi/src/resident/table.rs`, and thus a flash;
2. its name at the end of `order` in `sdk/decl/imports/order.toml`, by hand (`patchkit gen` stops until it is there);
3. its name in the `optional` list of `runtime/core/module.toml`.

The check `import-order` (part of `lint`) compares the number and order of the optional calls with the merge base and refuses a change without a new `RESIDENT_MAJOR`.

Two branches that each add a call can still get a conflict in the generated files, and in the function files when both add at one place. Do not solve a conflict in a generated file by hand: take one side of the file, then run `mise run gen:modules`, which writes it again.

A call with `kind = "helper"` has its C declaration in a header that you write by hand, and no generated function type. Do not use `kind` for a new call unless its prototype needs a C type that `sig` cannot give.

## Entry point and services

A module defines one constant, `dk_module` (`<dk/core/module.h>`), and reaches the device through named imports. The prototypes of the imports,
are generated into `include/dk/shared/imports.h` from the `[[import]]` entries of
`sdk/decl`. Each import has a `service`, a `since` (the runtime version that added it) and a `context`; the generated header repeats the last two
in the comment of each prototype.

A service that a service file (`.dks`) provides marks its imports `provided = true`; the file exports exactly those imports, in `sdk/decl` order, and its
`module.toml` has no `[[export]]`. A provided import takes one more optional field, `wrapper = "<module>"`: the module of the service's `dks/src`
(`fw`, `builder`, `glue`) that holds the function written by hand, for a function that converts a callback or a handle. An import without `wrapper` is a pure
wrapper over the service crate's `build::*` function (the name without `dk_` and a leading `module_ctx_`): `patchkit gen` writes it, with the type check against
the import's signature and the export list `gen_exports::exports()`, to `services/<service>/dks/src/gen_exports.rs`. A pure wrapper cannot take a
callback argument. A new call is an `[[import]]` and the `build::*` function; the generated file follows.

- [docs/MODULES.md](../docs/MODULES.md) says what a module is and why: the entry point, services and optional providers, the declaration tables,
  what `module.toml` fixes, the load path and the versions.
- [docs/MODULE-AUTHORING.md](../docs/MODULE-AUTHORING.md) has the steps and a code sample for a machine, an effect and a tool.
- The naming rules (`dk_<area>_<verb>`, `ctx` and `arg`, `_fn` callback types) are in [docs/plans/sdk.md](../docs/plans/sdk.md) section 10.

The headers of the services are `core/log.h`, `core/mem.h`, `core/time.h`, `platform/host.h`, `settings.h`, `files.h`, `io.h`, `hash32.h`,
`intro.h`, `param.h`, `samples.h`, `ui.h`, `input.h`, `usb_bulk.h`, `dsp_link.h` and `debug.h`, and `page/page.h` for canvas pages. The logical key names
(`DK_KEY_TRK`, `DK_KEY_TRIG(n)`, type `dk_key`) are in the generated `gen/keys.h`: `patchkit gen` writes them from `[input.keys]` of the device files.

Actions and their default keys are not calls: a module exports two const tables, and the shortcuts service binds them when the module loads. `platform/actions.h` declares `dk_module_actions`
(an action: id, label, trigger callbacks `on`/`off`; a value is a parameter, not an action) and `platform/bindings.h` declares `dk_module_bindings` (what controls an action by default: a source, a key chord with a hold key and a press key or key group, or a MIDI CC, NRPN or note number):

```c
static void open_page(void *arg, uint32_t index) { /* ... */ }

const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page", .kind = DK_ACTION_TRIGGER, .on = open_page},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def), .target = "mantra", .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_TRK, .press = DK_KEY_PAGE}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];
```

A shortcut that is for one page names it in `.scope`. Declare the page id once and use it in the view's desc and in the action, so a misspelt scope cannot leave a shortcut that never fires (`patchkit pack` cannot see which ids a module opens):

```c
static const char page_id[] = "mantra-page";
/* in the view: const dk_ui_view_desc desc = {.size = sizeof desc, .id = page_id, ...}; */
/* in the action: {..., .id = "clear", ..., .scope = page_id} */
```

`index` is 0 for a single key and the place of the pressed key for a key group (`DK_KEYGROUP_TRACK`). `module.toml` has no shortcut section (`[[shortcut]]` is refused). A module with default key bindings has a hard need on the `shortcuts` service (patchkit writes it): it loads with it.

## DspHost v1

`<dk/host/dsp_host.h>` (Rust: `dkrt_sdk::dsp_host`) is the one table a platform host publishes for the DSP it offers: `core/peer-audio` now, the SHARC host later. It is the `[[info]]` table `dsp_host`; a service finds it with `CoreApi::info(name_hash("dsp_host"))`, checks it with `DspHost::from_info` and takes the part it needs: the machines service `voices()` (VoiceHost v1), the samples service `samples()` (SampleStore v1). `effects` is reserved.

- The table starts with magic `DKDH`, major and minor (1.0) and its size, then `kind` (`DK_DH_KIND_SHARC` or `DK_DH_KIND_PEER`) and one pointer for each part: `voices`, `samples`, `effects`. A part is NULL when the host does not offer it. Each part is its own table with its own magic, major, minor and size, and its reader checks it: a part that fails its reader is absent for that reader.
- Services never branch on `kind`; it is for logs and HEALTH. Behaviour follows which parts are non-NULL and the device capability.
- Atomic publish: the magic of the table stays 0 until every part the host offers is ready, so a reader that sees magic 0 treats the host as absent. A host whose parts are initialised at link time (the peer's are) may set the magic in the initialiser; a host that sets its parts up at run time writes the magic last.
- The part tables are not `[[info]]` tables. `sdk/tests/host/dsp_host.c` and the Rust unit tests assert the same layout.

## VoiceHost v1

`<dk/host/voice_host.h>` (Rust: `dkrt_sdk::voice_host`) is the table of a platform host that plays a digikit machine voice on a track: `core/peer-audio` now, `core/dsp-voice` later. The host offers it as the `voices` part of its `dsp_host` table (see "DspHost v1" above); the machines service takes it with `DspHost::voices()` and is its only consumer. A device has one host. Modules do not call it.

- The table starts with magic `DKVH`, major and minor (1.0) and its size, then the host's limits (`tracks`, `types_max`, `payload_bytes_max`, `state_bytes_max`, `budget`, `flags`), a `ctx` and four calls: `install`, `bind`, `retire`, `stats`. New fields go at the end. A consumer needs the same major and at least the minor it knows.
- Every call runs in the UI task and does not block. It returns `DK_OK`, `DK_VH_LOADING` (call again, see the continuation rule of `install`) or a negative `DK_E_*` code.
- `install` takes the payload that patchkit packed for the host (opaque to the service; the host reads the voice description from the payload header, so the request has no `dk_machine_desc`), the parameter ranges, `dsp_cost_voice` and `owner` (the last field: the consumer id, the module record id, that installs the type; valid only while the type is installed; the host drops owner -> type when `retire` returns `DK_OK` and keeps nothing after; owner 0 is none or unknown, for the silent and placeholder types a service installs itself; it is the name SampleStore calls use for the type). `type_out` is in and out: a non-zero value on entry is the machine type the service requests (on SHARC it is the firmware machine type that stored projects use, so the service chooses it); the host uses exactly that type or refuses with an error and never returns a different one; zero lets the host choose and write the type. An `install` with no payload (`payload` NULL and `payload_bytes` 0), when no install of that type is in flight, installs the silent voice: it reserves a type that plays silence, or, for a type that is already installed, parks it in place (its tracks play silence and the type number stays reserved). A later `install` with a payload for a parked type takes it over, and `retire` frees a silent or parked type like any other. The host copies the payload during the first `install` call for a request (into host-owned memory or a host-owned staging buffer), and the caller's staging memory is reused afterwards. Continuation: when `install` answers loading with a non-zero `*type_out`, the request is accepted and `*type_out` holds the type it occupies (the requested one, or the one the host chose now); the caller continues by calling `install` again with that exact type in `*type_out` and `payload` NULL, which the host must accept. A call with a NULL payload and the type of the install in progress is a continuation, so a silent-voice request for the type in flight is taken as one too. Any other call while an install is in progress, also one identical to the first, answers loading with `*type_out` set to 0: it is not accepted and the caller calls again later with its full request. The host has one staging buffer, so one install is in flight; it ends with `DK_OK`, an error, or `retire` of its type, and an install its caller abandons holds the buffer until that `retire`. Once any call returns, the host holds no pointer into the request, the payload, or any service or module memory. The host keeps no callbacks into a service, so a service reload can retire its types and install them again from the new copy. It answers `DK_E_NOMEM` when `cost * voices` does not fit `budget` or a limit of the table is exceeded.
- Control values do not pass through the API: each host reads the firmware's track knob words itself.
- `bind(track, type)` is called for every host when a track's machine changes (type 0 is the stock machine). `retire` may return loading ("call again"), like `install`. While a type retires, every track bound to it plays the stock fallback (silent for digikit), and the host releases the type's placed code and voice state only when `retire` returns `DK_OK`. A consumer keeps calling `retire` until it returns `DK_OK` or an error. `stats` feeds PROFILE_DSP and HEALTH.
- `sdk/tests/host/voice_host.c` and the Rust unit tests assert the same layout.

## SampleStore v1

`<dk/host/sample_store.h>` (Rust: `dkrt_sdk::sample_store`) is the table of a platform host that keeps sample PCM for the voices it plays: `core/peer-audio` first. The host offers it as the `samples` part of its `dsp_host` table (see "DspHost v1"); the samples service takes it with `DspHost::samples()` and is its only consumer (policy stays there: which file goes into which pool index, card reads, conversion). Modules do not call it; they read their pool through `<dk/sample/pool.h>`.

- The table starts with magic `DKSS`, major and minor (1.1) and its size, then `entries` (pool entries of each voice type), `flags` (`DK_SS_STEREO`), `heap_bytes`, `chunk_frames`, a `ctx` and five calls: `reserve`, `write`, `publish`, `clear` and (minor 1) `free(ctx, &frames)`, the largest run of heap a reserve could be placed in now, in mono frames, owner-free because the heap is shared; it claims nothing and answers `DK_SS_LOADING` until the host answered (the samples service shows it as `dk_sample_pool_free`). New fields go at the end.
- The host owns placement: one PCM heap shared by all voice types and one pool table of `entries` records for each voice type, as SHARC has one table per module. A voice reads its table from its own data (the host writes `dk_sample_pool_entry` records, `ready` last); the payload of the voice host names the table (`runtime/platform/peer-audio/src/peer/payload.h`, a voice exports `<prefix>_pool`, a `dk_voice_pool` of `<dk/host/sample_store.h>` next to its `<prefix>_desc`: the byte offset of the table in the state of each voice and its entry count; patchkit packs the two words and refuses a table that does not lie after the bytes `note_on` clears and inside the state).
- Every call runs in the UI task, does not block and answers `DK_OK`, `DK_SS_LOADING` (call again with the same arguments) or a negative `DK_E_*` code. One command is in flight; a call made while another client's command is in flight answers loading and changes nothing.
- The calls name the voice type by its `owner`, the id passed in `dk_voice_install.owner`: owner 0 answers `DK_E_FORMAT` (no pool), an owner without an installed type `DK_E_NOT_FOUND`, an owner whose install is in flight loading. The owner is unknown again after `retire` of its type returned `DK_OK`.
- `reserve(owner, index, frames, rate, channels, &token)` claims heap space (`DK_E_NOMEM` when full) and gives the token the entry will carry: an epoch of the entry, never 0, changed by every reserve and never repeated. `DK_E_NOMEM` also when the free space is split into holes that are each too small (first fit, no compaction); `DK_E_FORMAT` for a type that holds no pool. Reserving a published or loading entry replaces it: it is hidden at once and the new sample takes its space.
- `write(owner, index, token, frame_offset, pcm, frames)` copies up to `chunk_frames` frames before it returns `DK_OK`, in order (`frame_offset` is the frames written so far). A host without `DK_SS_STEREO` folds stereo to mono as it copies; `pcm` is `frames * channels` values. No pointer is kept.
- `publish(owner, index, token)` makes the complete sample visible to the voices of the type from the next block; it answers `DK_E_FORMAT` for a stale token or fewer frames than reserved, which is also where a write the host refused is heard (the host takes a chunk only at the offset it has written, and publishes only when all frames are in, so no sample with a hole is published). `clear(owner, index)` hides the entry at once and releases its space at the end of the frame, however long a voice of the type plays: it answers loading only until the host answered.
- The read rule for voices: A voice that reads sample PCM from its pool table reads `ready` and `token` of its record again before every read of the PCM (once per block at least) and never reads from a base it latched in an earlier block without that check; a record that is not ready, or whose token is not the one the voice started with, ends the voice without a read. The host relies on it: it hides a cleared or replaced entry at once (ready 0, the next epoch's token) and releases or reuses the space without waiting for any voice. The machine voices follow it (the SHOT voice reads its record at every block; the square-wave voice of the peer host test `runtime/platform/peer-audio/tests/square-voice.c` re-reads ready and token in every block).
- A caller that stops repeating a waiting call blocks nothing: the host stores the answer when the peer gave it, frees the mailbox for the other calls and gives the stored answer to the call that comes back.
- `sdk/tests/host/sample_store.c` and the Rust unit tests assert the same layout.

## Include paths

The build passes these search paths, in this order:

- ColdFire C and assembly: the module's `build/gen/`, the module's `src/`, `ports/bindings/inc`, then `sdk/include`.
- SHARC+ assembly: the module's `build/gen/`, the module's `src/`, `sdk/dsp/contract`, `sdk` (for `#include "dsp/<concept>/<name>.inc"`), then the directories of the module's sources.

A header in the module's `src/` is shared by C and SHARC+ sources. Use only decimal `#define`s and `//` comments on their own line: the SHARC+ assembler keeps a trailing comment in the macro text.

## Tracing

Start with the [DSP profiling workflow](dsp/README.md#profile-a-module-and-compare-two-builds).
A normal module build supports dispatch costs and emulator or rig hotspots without any author-inserted marks.
Add the marks below when a log or fault record needs an explicit checkpoint inside your code.

| Side | Include | Macro | What it does when on |
| --- | --- | --- | --- |
| ColdFire C | `<dk/core/trace.h>` | `DK_TRACE_LOG("msg", value);` | Calls `dk_log(DK_LOG_TRACE, msg, value)`: the message (24 bytes kept) and a word go to the runtime's log ring (`dk:log`). |
| SHARC+ | `#include "dk_trace.inc"` | `DK_STEP(3, R0);` | Loads the step number 3 into the scratch register `R0` and stores it in the word `_dk_step`. Pick a register that is free at that point: SHARC+ cannot store an immediate to memory. |
| SHARC+ (a service's dispatch code only) | `#include "dk_trace.inc"`, `#include "dk_span.inc"` | `DK_SPAN_BEGIN(skip, _dv_diag + 124, R3, I1);` | The span of a module call for the DSP stats window (docs/plans/profiling.md 13.1): with stats off a load, a compare and a jump. R3 and I1 must be free at the site; `dk_span.inc` holds the routines and takes `DK_SPAN_PTR_WORD` and `DK_SPAN_ROW_CODE` from the including file. Content modules do not use it (`check:layers`, rule spans). |
| SHARC+ (core/dsp-voice's block hook and the machines service's dispatch code only) | `#include "dk_dispatch.inc"` | `DV_GUARD_SCAN(_dv_gchk, I0, R4, R0, R1, R9, R13)` | The output guard's scan (the largest magnitude of a block, two instructions a word) and `DV_ACTIVE_BUILD`, the per-block bitmap of the slots that take the full path (built by `_dv_block`, the hook of `dsp.frame.site.frame_rx.copy_block`, read by the dispatch code). The two stubs and the two dispatch files include it; the macros take the registers and the field layout as arguments. |

The C macro is `DK_TRACE_LOG` because the build define is `DK_TRACE` and a function-like macro of that name would clash with it.

Build with `--trace` to switch them on: `mise run module:pack -- ID --device dt2 --trace`, `mise run module:check -- ID --trace`
(size lines), `mise run dk:dev -- ID --store ID --trace`. `--trace` defines `DK_TRACE` for the C sources (`-DDK_TRACE`) and the SHARC+
sources (`#ifdef DK_TRACE`), and sets bit 31 of the header word at 0x30 of the `.dkm` (`patchkit dkm-info` prints `trace yes`; a runtime
that does not know the bit ignores it). Traced and plain objects are cached apart (`out/cache/dko/<id>+DK_TRACE/`).

What you see:

- DIGIKIT, ABOUT: the module's result row ends in ` TRACE` (for example `- OK TRACE`).
- The fault record: the core clears `_dk_step` before each call into a module, the block tail copies it into the block's reply record, and the fault record prints the step of the last block that ended, for example `FX SEND STEP 3`. A step stored in the call that stops the DSP is lost with the core: put the mark before the call that you suspect on an earlier block, or make it a state that holds from block to block.
  A traced module imports `_dk_step` from `core/dyndsp`; a runtime without that export refuses it with `DSP IMPORT`.
- The log: the `DK_TRACE_LOG` messages.

Off means off: without `--trace` both macros expand to nothing (the arguments of `DK_TRACE_LOG` are not evaluated), the objects have no extra
instruction, data or import, and the `.dkm` is byte-identical to one built from sources without the marks
(`packages/patchkit/tests/trace.rs`). A `DK_STEP` costs two instructions when on. Use stable step numbers at
function boundaries and state transitions, using a scratch register that is dead there. The fault record
reports the last completed block's step. Use the plain build for an instruction comparison.

## Modules never touch hardware

A content module (everything outside `core/*`) reaches the device only through the runtime table and the services. It does not address a
peripheral, the flash, the FPGA or the peer CPU. Each device file lists the windows that only the firmware and `core/*` drive
(`[protect] windows` in `devices/*.toml`, evidence in [finding 141](../docs/findings/141-syntakt-analog-and-nor-paths.md)). `patchkit pack`
refuses a module whose objects hold an address in such a window of any device it is built for: the addend of a relocation, the value of
an absolute symbol, a word of a data section, or a 32-bit operand of an instruction (absolute long or immediate `.l` of `move`, `lea`, `pea`,
`jsr`, `jmp`, `ori` to `cmpi`, the bit instructions). The error names the window, the device, and the section and offset (or the relocation's
section, offset and symbol). A content module imports only from the runtime table, so there is no firmware routine name to check.

A window below 0x10000 (the Syntakt's FlexBus CS1 at address 0) is checked against absolute-symbol relocations only. A literal below 64 KiB is an
ordinary offset or constant, so those are not checked: a module that builds a low address in a register is not caught.

Accepted residual risk: a constant table can hold a word inside a window by chance (a 32-bit value such as `0xFC05C034` in a lookup table or a
`.l` immediate). The pack refuses it. The module author changes the table layout (another scale, an offset, 16-bit entries). There is no override.

## Writing modules

See [docs/MODULE-AUTHORING.md](../docs/MODULE-AUTHORING.md). The plan for the SDK API is [docs/plans/sdk-api.md](../docs/plans/sdk-api.md).

## SDK-surface coverage

`patchkit-tools imports` lists the SDK imports each `.dkm` links (its import table; service calls are imports too, so one table covers them). `patchkit-tools coverage` compares the union over the packed modules with the `[[import]]` list of `sdk/decl`, by service. An import that no packed module links fails the run, unless `sdk/coverage-allow.toml` lists it with a reason; an allow-list entry that a module links, or that is not in `sdk/decl`, fails too. A linked name that sdk/decl does not list is an error, except in a service file (`.dks`) for its own link names (`dkc_*`, `dk_fw_*`, `dk_exit_*`, `dk_tail_*`, `dk_ret_*`, `dk_stock_*`, `dk_provider_declare_row`; `SERVICE_LINK_PREFIXES` in `coverage_cli.rs`). An `[[import]]` marked `internal = true` is called by the runtime, so it needs an allow-list entry. Not observable from a pack: the values a call passes (glyphs, routes, parameter kinds, the constants of `[machine]`, `[fx]` and `[page]`) and whether a linked call runs. The fixture calls that close a gap are compiled and linked, and some never run (the `probe` flag of `test/entry-demo`).

```sh
pnpm nx:pilot run patchkit:sdk-coverage     # packs every module (cached), then the report; not cached itself
dist/patchkit-tools/patchkit-tools imports [--json] dist/modules/dt2/entry-demo.dkm
dist/patchkit-tools/patchkit-tools coverage --sdk sdk/decl --allow sdk/coverage-allow.toml [--json] dist/modules/*/*.dkm
```

```text
sdk imports: 116 total, 106 covered, 10 allowed, 0 uncovered (108 modules)
  dsp_link   2/2 covered, 0 allowed, 0 uncovered
  helper     3/6 covered, 3 allowed, 0 uncovered
  ui         18/18 covered, 0 allowed, 0 uncovered
  usb_bulk   8/10 covered, 2 allowed, 0 uncovered
    allowed    dk_usb_bulk_takeover (removed: always returns DK_USB_BULK_E_STATE, kept for the import table)
```

Without `--allow` the same files give 106 of 116 covered. A new `[[import]]` needs a call in a fixture or a module, or an allow-list entry with a reason; the exit code is 1 otherwise. Unit tests: `cargo test -p patchkit --lib coverage_cli`.
