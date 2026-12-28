# The parameter table (plan step 3d, second half)

Status: agreed with Em, 2026-12-24, all four recommendations. PR 1 of section 4 is built: the reader, the layouts, the header, the packer's checks and the id lists. PR 2 is in progress: the system package reads a module's tables and `machines` and `fx` build their rows from the entries it gives them; the machine contract of section 5 and `machine-minimal` are built, and every module, fixture and SDK template that declares a machine or an effect has moved to the tables. **[C]** An effect with no page, which `dk_fx_add` without `dk_fx_add_page` made, has no table form: the fixtures `dsp-facts`, `sharc-probe` and `step-beacon` took a page with the MIX knob. **[O]** whether the tables need that form is not decided. PR 3 is built: the builder calls are gone (`machines` 0.14.0, `fx` 0.11.0), a module built before it is refused with `E_CONTRACT` (`OTHER RUNTIME` in MODULES; "built for an older SDK" at pack for a module with no tables), and the old-against-new tests are replaced by the recorded rows. The reason shown for a refused live module (section 7) is still to do. Model agreed in plan 4.4; proven on the host in [finding 226](../findings/226-parameter-declaration-probe.md), where the tables of `pluck`, `shot` and `ascend` gave the same rows and DSP words as the builder calls. Base: `machines` by concept ([design](machines-structure.md)) merged.

## Decisions (Em, 2026-12-24: yes to all four)

1. **The tab of a made knob page shows the machine's short name**, unless the module gives the page other texts. **[C]** The first decision changed `pluck`'s tab on the Digitone II from "PLUCK" to "PLK"; the tab now reads what it read before. A `dk_page_def` with no `draw` and no `input` names the knob page of its machine: only `label` and `short_label` count, it has no binds, flags or argument, takes no canvas place, a machine has one at most, and the machine has a parameter. A page with only one of `draw` and `input` is refused. The one rule is `page_kind` of `packages/module-tables`, for the packer and the device.
2. **Every module must be rebuilt.** The 18 builder calls go, so a module built with the old SDK is refused with a clear message. Both ways work side by side for two PRs, only so that our own modules move in between. Recommended while there are few modules.
3. **We do not wait for the common module test suite.** The plan wanted its steps 0 to 4 first; they are not finished. The proof used instead: every module's rows are compared, old way against new way, before its builder calls are deleted. Recommended.
4. **An LFO may move a parameter unless the module says no.** Recommended.

## 1. Today

A module describes its machine by calling functions in `init`: add a machine, add a page, add a parameter, set its glyph, set its range. 8 modules, 2 templates and about 31 test modules do this, `shot` with 21 calls beyond its parameters. Three things follow:

- The order of the calls is the order of the DSP words, which only a comment says. Projects save by position, so swapping two calls silently gives saved values to the wrong knob.
- Nothing outside the device can know a module's parameters without running it. The workbench, MIDI, snapshots and bindings all need that list.
- `machines` and `fx` each carry a collection and a builder for it.

## 2. After

```c
const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "pluck", .label = "Pluck", .short_label = "PLK"},
};
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def), .id = "decay", .unit = "pluck",
     .label = "Decay", .short_label = "DECAY", .max = 127 << 8, .def = 64 << 8, .glyph = &dk_glyph_env_decay},
};
```

`pluck` then needs no `init`. There is one table per kind of thing: machines, effects, parameters, custom pages. A module has only the ones it needs.

**Fields of a parameter:** id, unit, two labels, glyph; min, max, default; knob feel, tune role, latched; for an effect the decimal range its DSP reads; "stays above" another parameter with a least gap (#1220); click handler; no-LFO flag; scope, only for a parameter without a unit.

**Rules the packer enforces, before anything reaches a device:**

- A table or a callback at an odd address is refused at pack. The loader refuses such a module, so it would pack and not load.
- An id is never removed, renamed or reordered. Each module commits a list of its ids beside `module.toml` (`declared_ids.txt`, one id a line in table order; `mise run module:pack -- ID --device dt2 --write-ids` writes it); a change that breaks saved projects fails the build. Adding at the end is allowed.
- A parameter id is used once in the module, over all machines, effects and settings: a caller and a saved mapping name a knob by module and id only (`TargetId`). Labels may repeat. The loader does not check it; `next` ends for every file.
- A field that makes no sense for its kind is refused (a route on a machine, a word range on an effect knob).
- The rows a module needs (`[uses]`) are counted from the table; today they are measured by running `init` in the emulator.

## 3. Who owns what

| Piece | Owner |
| --- | --- |
| Layout and limits of the tables | `sdk/decl`, which generates the C asserts and the Rust constants |
| Reading a table from a module, every access checked, no module code run | the crate `packages/module-tables` (`no_std`), used by the loader and the packer |
| The declaration of each loaded module, read and checked once before `init` | the system package (`package/declarations`), with the decode `module_tables::ModuleDeclaration`; a service asks for one entry at a time (`CoreApi::declared_*`, `dkrt_abi::declared`) and learns the counts with the module's commit |
| Checking a whole declaration | one function in that crate, called by the packer |
| Building rows | `machines` and `fx`, from the entries: in each, `Build::declare` (`build/declare.rs`, `declared/declare.rs`) fills the collection of the module and `lower` (`build/lower.rs`, `declared/lower.rs`) writes its records; the row bytes as today |

The services do not read module memory: with the reader and the check linked into `machines.dks` it was about 21 KB larger and past the 128 KiB of a service file. The device checks only what protects it from a damaged or hand-made file: a table's count, its limit, its stride and that it lies whole in the image; every string, function and glyph inside the image; a text that fits its field; a `unit`, an `above` and a bind that name an entry; a draw function for a page. What only makes a wrong row (an id's characters, an id given twice, an empty label, a range, a field of another kind, the routes) is the packer's check and is not repeated.

**No row word is copied from a stock template without a reason.** Issue #1464 came from such a copy: a knob's look brought another knob's LFO permission with it. PR 2 lists all 15 words of a row with what sets each: the declaration, the device profile, or the template on purpose, with the reason. Known copies to settle: the value class (which gates p-locks), +0x18 and +0x1c (CC and NRPN) and +0x20 (meaning not traced).

### The words of a machine's parameter row

A row is built from the `[rows] recipe` of the device file (`lower_param_row`), then `machines` sets the LFO word. A declared parameter and one added by builder calls take the same path (`machines`, `build/declare.rs` fills the same collection), so every row word below is the same for both. **Template** is the stock row of the knob's kind (`feel`, `[modules.templates]`). **[O]** marks a copy whose reason is not traced or not wanted: today's value is kept.

| Word | Offset | What it is | What sets it | Why, when it is the template |
| --- | --- | --- | --- | --- |
| 0 | +0x00 | owner type | template | the CC and NRPN owner test and the group of the LFO list read it (findings 237, 239); a stock owner passes both. **[O]** the owner is the template's (on the Digitakt II a sample machine's), not our machine |
| 1 | +0x04 | mirror index | device profile: the knob position, which the declaration order and `param_slots` give | |
| 2, 3 | +0x08, +0x0c | minimum, maximum | declaration (`min`, `max`); on the tune slot the template's range | the stock TUNE knob keeps its stock range |
| 4 | +0x10 | default | declaration (`def`), held in the range | |
| 5 | +0x14 | flag of the value formatter | template | how a knob of this kind shows its value |
| 6 | +0x18 | CC, and the second CC | Digitakt II: the knob position (high), template (low). Digitone II, Syntakt: template | **[O]** every knob there sends the template's CC (finding 239) |
| 7 | +0x1c | NRPN | Digitakt II: the knob position. Digitone II, Syntakt: template | **[O]** as word 6 |
| 8 | +0x20 | not traced | template | **[O]** read by no MIDI code; no reader found |
| 9 | +0x24 | which LFOs may move it | device profile: the word of the fader template (finding 237); 0 when the declaration says `DK_PARAM_NO_LFO` | |
| 10 | +0x28 | name | declaration (`label`) | |
| 11 | +0x2c | owner name | template | **[O]** the template's text ("Sample", ...), not the machine's name; where it shows is not traced |
| 12 | +0x30 | short name | declaration (`short_label`) | |
| 13 | +0x34 | value formatter | template | the number format of the knob's kind (not on the Syntakt, whose row ends at word 12) |
| 14 | +0x38 | constant in every stock row | template | **[O]** meaning not traced (not on the Syntakt) |

The registry column behind the row holds the two names, the template, the slot and the range. The **template decides the value class**, and the value class decides whether a step can lock the knob (finding 200): that copy is on purpose, the knob kind's own class. **[O]** a p-lock of a machine knob has not been run.

The builder collections of both services and the packer's second decoder of action tables go.

### Words of an effect's row

An effect's lowering needs no device profile: it makes the collection the builder calls make, and the profile enters when the effect is placed, as before. The page takes the effect's `label` as its title and `short_label` as its tab. An effect that cannot run on the master must name `route_def`.

One knob or MIX row of `fx_param_rows`, 15 words on the Digitakt II and the Digitone II. "Template" is the stock row named by `[fx] template_percent`, `template_bipolar` (chosen by the parameter's `display`) or `template_mix` (the MIX row). Offsets are those of findings 02, 64 and 149.

| Word | Offset | What it holds | Set by | Why |
| ---: | --- | --- | --- | --- |
| 0 | +0x00 | owner | template | the object the firmware's set and get reach: the kit's effect values |
| 1 | +0x04 | index in that array | device profile, `value_indices` | indices no stock parameter uses |
| 2 | +0x08 | minimum, 0 | service | the knob is a raw word; the DSP gets `dsp_min` to `dsp_max` |
| 3 | +0x0c | maximum, 0x7f00 | service | as above |
| 4 | +0x10 | default | declaration: `dsp_def` as a word; MIX: `mix_def` | |
| 5 | +0x14 | flag for the formatter | template | goes with the formatter of word 13 |
| 6 | +0x18 | CC and NRPN | template | **[O]** kept as today. A new row is in no owner map, so none comes in; whether a turn sends the template's out is not measured |
| 7 | +0x1c | per-owner key | template | **[O]** kept as today: meaning for a new row not traced |
| 8 | +0x20 | unknown | template | **[O]** not traced |
| 9 | +0x24 | unknown bit mask | template | **[O]** not traced |
| 10 | +0x28 | long name | declaration, `label` | |
| 11 | +0x2c | owner name | template | goes with the owner of word 0 |
| 12 | +0x30 | short name | declaration, `short_label` | |
| 13 | +0x34 | formatter | template | the display the parameter asks for |
| 14 | +0x38 | constant | template | the same in every stock row sampled |

The registry row behind it holds the two names, the template, slot 0, minimum, maximum and default. The value class, which decides p-locks, is the template's: the Delay class of `template_percent` does not lock (finding 64); **[O]** the classes of the other two templates are not checked. The row of a send knob is the same with the owner of `send_template`, the class of `template_percent` and -1 in word 6 (finding 64), and is made by the service alone. The page row holds the tab and title of the declaration and the codes of the knobs in table order.

`DK_PARAM_NO_LFO` passes the check on an effect parameter and changes nothing: an effect's knob takes no LFO today.

### Row words still open

The one list of the words that are copied from a template without a known reason. Today's value is kept for each.

| Row | Word | Offset | Copied | What is not known or not wanted |
| --- | ---: | --- | --- | --- |
| machine | 0 | +0x00 | owner type | **[O]** the owner is the template's, not our machine |
| machine | 6 | +0x18 | CC, and the second CC | **[O]** every knob sends the template's CC on the Digitone II and the Syntakt |
| machine | 7 | +0x1c | NRPN | **[O]** as word 6 |
| machine | 8 | +0x20 | not traced | **[O]** no reader found |
| machine | 11 | +0x2c | owner name | **[O]** the template's text, not the machine's name |
| machine | 14 | +0x38 | constant of every stock row | **[O]** meaning not traced |
| effect | 6 | +0x18 | CC and NRPN | **[O]** whether a turn sends the template's out is not measured |
| effect | 7 | +0x1c | per-owner key | **[O]** meaning for a new row not traced |
| effect | 8 | +0x20 | unknown | **[O]** not traced |
| effect | 9 | +0x24 | unknown bit mask | **[O]** not traced |

## 4. Pull requests

| PR | Content | Proof |
| --- | --- | --- |
| 1 | The shared reader crate, the loader and the packer on it; the table layouts in `sdk/decl`, the header, the packer checks and the id lists | no behaviour change; host tests; packs of existing modules identical |
| 2 | `machines` and `fx` also read the tables; all our modules, templates and fixtures move, each compared with its old rows; the reason is shown for a live module that is refused (section 7) | rows equal for the same module declared both ways, on all three devices; one device run |
| 3 | The old way goes: the builder calls, their imports, code, docs and skill text, with `dk_machine_param_get` and `_set` | the last device run |

PR 1 was two PRs before (the reader, then the layouts and checks); Em asked for one on 2026-12-26.
PRs 2 and 3 share device runs where they can; the list comes to Em first.

## 5. Tests

The work is split so that each step is a function from data to data: bytes to a declaration, a declaration to a verdict, a declaration and a device profile to rows. None needs a device, a running service or a global.

```text
module bytes -> read -> Declaration -> check -> problems
                             |
                             +-> lower(profile of the device) -> rows
```

| Level | What it tests | How |
| --- | --- | --- |
| Unit | `read`: a good table; a count too large, a pointer outside the module, an odd callback, a shorter entry of an older SDK | made-up bytes behind one memory trait, no built module |
| Unit | `check`: one case per rule, and an id removed, renamed or reordered | made-up declarations |
| Unit | `lower`: ranges, roles, word order, LFO flag, per device | the three real device profiles as data |
| Contract | what every reader of a declaration must do | one suite, run by `machines` and by `fx` over a fake core: rows appear on load and are gone after unload; a refused declaration leaves nothing behind; a second load gives the same rows; an unknown unit is refused by name |
| Contract | what every module must fulfil | found by convention: each folder with a `module.toml` gets the same cases (its table reads, passes the check, matches its id list, lowers on each device it targets). A new module gets them with no test to write |
| Contract | what every machine must do on `machines` (moved here from the `machines` restructure by Em, 2026-12-25) | same way of finding modules: each knob has its row, range, default and page place and is an LFO destination; the machine is listed once under its label; a second load changes nothing; a refused load leaves nothing; an unload gives everything back; a reload keeps the number. Comes with PR 2, for modules that declare a table. Its first subject is a small test machine, `machine-minimal`: one page and a parameter on each of the 6 knob positions that every device has (a module has one list of ids for all devices) |
| Integration | packer and service read the same built module the same way; the loader starts a module that has no `init` | real built files, no firmware (the runtime's assembly tests) |
| Device | only what the firmware shows: the stock page draws a table-declared knob, a turn reaches the sound, a kit keeps it over save and load, the LFO list offers it | at most two test files per device, reusing the machine and effect tests that exist |

- **Old against new.** While both ways exist, a host test lowers every module both ways on all three devices and compares every row. Equal rows mean the firmware cannot see a difference, so moving a module needs no device run of its own. The test is deleted with the builder in PR 3.
- **Why the machine contract waits for the table:** today a row exists only after the module's `init` has run on the ColdFire. A harness to run it on the host would be thrown away with the builder.
- **No new device test per module or per field.** A rule that the unit or contract tests can see is not repeated on a device.
- **Device runs:** none for PR 1 if the bytes of `shortcuts` stay. One small run after PR 2 (a declared machine and a declared effect on each device that has them), one at the end of PR 3. Each list and its time go to Em first. The gate will ask for more, because the build tool changes; the byte and row comparison answers for the rest.

## 6. Size

On the device the reader is estimated at a few KB in each service, against the builder code that goes; measured in PR 2 and PR 3. A module gets smaller: `init` code becomes constant data. If a service ends up more than 1 KB larger after PR 3, the PR says why.

## 7. Risks

- **`shot`** has everything unusual: click handlers, two drawn pages, knobs shared between them. The host probe covered it; it moves last, alone.
- **A module that has both** a table and builder calls (between PR 2 and PR 3) is refused, so there is never a question which wins.
- **A loader run with no `init`** is accepted by reading the code, not yet by running it: the first test of PR 2.

- **Open, to answer in PR 2: a module that is already live and is refused later.** The packer checks every table, but on the device only `machines` or `fx` checks its own, when a module attaches. If that service is reloaded and refuses a module the user is playing, what do they see and hear? Rule to aim for: the module is taken out as if it had been unloaded, with a named reason in the list and the log, and never stays half there. First read how a failed attach is handled today; a contract case for both services pins the answer.

## 8. Not in this step

List, read and set by id (3e, which uses this table), bindings and MIDI, offsets, and new names for the other SDK calls.
