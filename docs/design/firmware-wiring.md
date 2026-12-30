# How a service is wired to the firmware

Status: **agreed with Em, 2026-12-21. The generated lists and the missing-address rule (sections 2 and 3) are built. The facet (section 4) is built in a smaller form and `call_if_bound` is gone (2026-12-26, [machines by concept](machines-structure.md) section 3).** Step 3d of the [extensible architecture plan](../plans/extensible-architecture.md) (4.7, 6.1). Counts were taken from the code on that day.

**Goal.** Each hook is written once. A firmware function, hook site or behaviour that a device lacks stops the build, unless the service says that it is meant to be missing.

## 1. Today

1. `ports/fw/lfo.toml` describes the spot in the firmware: registers, context, devices. The port files hold its address for each firmware.
2. `services/lfo/dks/module.toml` says which function goes there (`[[hook]]`).
3. `services/lfo/dks/src/lib.rs` says the same again in `service!( hooks = [...] )`.
4. `patchkit-tools service-check` compares 2 and 3.

What a missing part does:

| Missing | Today |
| --- | --- |
| a hook site | the service is not packed; a hook marked `optional` is left out in silence |
| a firmware function | its address is 0 on the device; `machines` guards 16 functions with `call_if_bound`, which skips the call and returns a neutral value |
| a behaviour | only a facet fails the build, and only `sequencer` has one |

**The 16 guarded functions, checked against the three port sets:** 13 exist on all three devices, so their guard can never act. Three are real differences: `current_track_type` exists only on the Digitakt II, `native_sound_index` and `native_library_sound` only on the Digitone II. `NATIVE_FONT_OPERAND`, a firmware value that `machines` reads, was missing on the Syntakt until its port gained `cf.page.data.native_font_operand`; it needs no declaration now. `fx` and `project` call three firmware functions in all, and all of them exist on every device they target.

## 2. One list: `module.toml`

The hook, fill and patch lists of `service!` are generated from `module.toml`, as the exports already are (`gen_exports.rs`).

```toml
# services/lfo/dks/module.toml: written by hand
[[hook]]
name = "cf.lfo.hook.wave_name"
entry = "lfo_ui_name4"
```

```rust
// services/lfo/dks/src/gen_hooks.rs: written by `patchkit gen`, never edited
use crate::hooks;

pub fn hooks() -> [Hook; 3] {
    [
        hook("cf.lfo.hook.wave_name", hooks::lfo_ui_name4),
        ...
    ]
}
```

```rust
// services/lfo/dks/src/lib.rs
service!(Owner, "lfo", &KINDS_LFO, parts = [Records, Query], hooks = gen_hooks::hooks());
```

- An entry without a function in `hooks.rs` does not compile. A service that builds one file per device gets one list per file, from the `devices` of each entry.
- **Why TOML and not Rust:** the packer, the port builder and the card tools need the list for each device without compiling or running the service.
- The code of `service-check` that parses the Rust lists and compares them is deleted.

**`optional` goes for known differences.** `lfo` marks its three-letter name hook `optional` because the Digitakt II has no such spot. Nothing says so, and a site lost by mistake on the Digitone II would look the same. It becomes `devices = ["dn2"]`. `optional` stays only for a difference between firmware versions of one device, with a reason.

## 3. A missing address stops the build

The packer knows every firmware name a service file uses and, from the ports, which devices have it. A name that a target device lacks is an error:

```text
core/services/machines: firmware name `cf.page.fn.native_library_sound` has no address on the port dt2-1.17: declare it in the module's module.toml, and guard the use on the other devices:
[[firmware]]
name = "cf.page.fn.native_library_sound"
devices = ["dn2"]
```

`[[firmware]]` is for a file that serves several devices and has a call that only some may make. It does not change the packed file, the loader or the flashed image: the name still resolves to 0 on the other devices.

**Built (PR B).** The rule is `port::takes_missing_on_ports` in `patchkit-firmware`, the one place for hooks and for names: `patchkit pack`, `service-check` and `patchkit port build` call it. `build_data` reads the `module.toml` of every service (`patchkit_module::service_takes`) and checks, for each service, the `ports/fw` names that list it in `users`, its `[[firmware]]` entries and its `[[hook]]` entries against the ports of its `[targets]`. A name or hook that a target lacks is an error naming service, name and port, unless it is declared (`devices` here and on a `[[hook]]`) or the hook is `optional`. An entry whose name every other target has too, or that no target has, is an error as well, and so is a name declared twice for a common device, for a device the module does not target, or (a `[[firmware]]` name) for every device of the module. A `[[patch]]` site is checked like a hook. Which step checks what: `patchkit port build` checks the names `ports/fw` lists for each service in `users`, plus the manifest; `service-check` checks the manifest only (hooks, patch sites, `[[firmware]]`); `patchkit pack` checks the manifest and the `cf.*` names the service's object really uses (`pack::firmware_names`), so a service outside `core/services/` (a third-party one, the site) is covered when it is packed, in the browser packer too. The targets of a service are its `[targets]` and its `ports` together, as the build picks devices. A `when` filter is limited to those targets; only a device named in `devices` can be outside them (an error). Packing a service that has a take or uses a firmware name, with no ports data (`PackOptions::ports` is `None`) or with ports that cannot be read, is an error, not an unchecked pack; so is `needs_ports` for a patch-only or a `[[firmware]]`-only service. Only a module with `role = "service"` has takes: an image module that names an address its port lacks fails at link (`unresolved extern symbol`) unless it lists it in `optional`. The check found these existing cases and declares them (`machines`: 27 names, three of the plan's facet functions, the filter functions and sites, the type-reader calls and other machine and page names; `lfo`: the site `cf.lfo.site.wave_name3`). `lfo`'s hook `wave_name3` stays `optional`: `devices` packs a device mask where `optional` packs the optional bit, so its `.dks` would change.

`call_if_bound` is then deleted: the 13 guards that never act go at once, the other three with the facet.

## 4. The behaviour that differs: a facet

The three functions are parts of one question that `machines` asks: what machine type does the sound selected on the machine page have? That is one facet:

```rust
/// The machine type of the sound selected on the machine page: the browser's sound, or else the track's.
pub trait MachineTypeFacet {
    fn machine_type(page: &MachinePage) -> MachineType;
}

impl MachineTypeFacet for Dt2 { ... }   // the firmware's track type function
impl MachineTypeFacet for Dn2 { ... }   // the browser's or the track's sound, then its type
impl MachineTypeFacet for St  { ... }   // the track's sound, then its type
```

No default methods. **[C] 2026-12-26:** built as two ways of one trait in `machines`, `Asked` and `Read`, picked at run time; the Digitakt II and Digitone II keep one file ([machines by concept](machines-structure.md) sections 3 and 4).

## 5. Adding a hook or a device

**A hook:** find the spot with `firmware-query`; describe it in `ports/fw`; `mise run patch:port` finds its address on each firmware; add one `[[hook]]`; `patchkit gen`; write the function. One step fewer than today.

**A device for a service:** add it to `[targets]`. The build then lists what is missing: hook sites, firmware functions, facets. Nothing is packed until each is there or declared as missing.

## 6. Structure and size

**Structure.** Each fact and each job has one place:

- where a spot is: `ports/fw`; what a service puts there: its `module.toml`; what the code does: `hooks.rs`, which reads the arguments and asks the owner;
- the generator turns the list into Rust and decides nothing; the packer checks it against the ports and generates nothing;
- a facet answers one question about a device and holds no state. What is the same on all devices stays outside of it.

A facet is made when two devices really differ, and never ahead of need. A difference that is only a number stays data.

**Names, places and test selection.** A test is picked because a built file it loads has changed, and a built file changes only when its code does. So the layout decides how wide a selection is, and no list has to be kept by hand:

- a file is named after the concept it holds, and a device only ever names an implementation: `src/shown_sound_facet/{dt2,dn2,st}.rs`. No `device_utils.rs` and no folder per device with a bit of everything in it;
- with one file of `machines` per device, a change to the Digitone II part leaves the Digitakt II file alone, and with it all Digitakt II tests;
- `gen_hooks.rs` lies beside `hooks.rs` in the service. The generator writes only the services whose list changed, so a new hook in one service touches no other;
- a test lies with the feature it checks, and the devices it runs on follow from the service's `[targets]`. No list of devices, files or tags is added for this step.

**Size.** This step may not make a service larger, on the card or in memory:

- the generated list holds the same entries as the list it replaces, and nothing is added to the packed file or the loader;
- the 13 guards go, and with them their code;
- the choice of a facet is made at build time, so there is no table of functions and no branch for other devices. The file of `machines` for one device holds only the code of that device, and a card holds only the file of its device.

If a step grows a service all the same, it stops and the reason is shown first.

## 7. Tests

- Generator: from a small `module.toml` with a hook, a fill, a patch, a device filter and two files. Checks the list each file gets.
- Packer: a function that one target lacks is refused by name; with `[[firmware]]` it is packed; a stale `[[firmware]]` entry is refused.
- The host suite of a service sees the hooks through the same generated list.
- **Device tests:** the generated list should compile to the same code. If `patchkit objdiff --strict` shows that, no device test runs. If a file differs, its own tests run.

## 8. Order

1. The generated lists, one service at a time: `lfo`, `fx` and `project` first, then `samples`, `sequencer` (agreed with its session first) and `machines` (after #1220).
2. The rule of the missing address (done, PR B): the port builder, `pack` and `service-check` share it; the names `machines` and `lfo` lack on a device are declared in their `module.toml`.
3. The 13 guards go, with the restructure of `machines` (3b), and the facet after them (both done).

Status: `lfo`, `fx`, `project`, `machines` and `sequencer` take `hooks = [..gen_hooks::hook_words]` (written by `patchkit gen` from `module.toml`). The `lfo` object is byte-identical to the one with the hand-written list; `fx` and `project` differ in the layout of read-only data and the order of stack temporaries (same bytes of data and same code otherwise); the cause is not found yet (not the function boundary: a generated macro gave the same objects, not the line numbers of `lib.rs`, not the formatting of `gen_exports.rs`). The others keep their lists in `service!`, so `svccheck` still compares `service!` with `module.toml` for them; that comparison goes when the last service moves.

Follow-up for PR 2b-2, which rebuilds every service anyway: evaluate the name hashes at build time (a const table of `(hash, entry)`). A first try made the objects smaller (`.text` -340 bytes `fx`, -118 `lfo`, -188 `project`; `.rodata` -173, -40, -88) but not byte-identical, so it was left out of the generator step.

It starts after the canonical objects and the three restructured services are merged.

## 9. Not in this step

- `users = [...]` in `ports/fw` is a third, hand-kept list of who uses a spot. It could be worked out from the manifests. It changes nothing in what is built, so it is left for later.
- The names of return addresses for the assembler (`[object.externs]`).

## 10. Agreed (Em, 2026-12-21)

1. One list in `module.toml`, with the Rust list generated.
2. A missing firmware function stops the build, unless it is declared.
3. `optional` only between firmware versions; a device difference is written as `devices`.
4. `machines` builds one file per device once it has a facet. **[C] 2026-12-26:** not built.
