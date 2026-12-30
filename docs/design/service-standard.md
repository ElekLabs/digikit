# The standard service: layout, template and shared tests

Status: **agreed with Em, 2026-12-21; being built.** It makes section 4.6 of the [extensible architecture plan](../plans/extensible-architecture.md) the thing a new service starts from, and the thing the checker holds it to. Modules have the same idea in the [common module suite](../plans/common-module-suite.md).

## 1. What is wrong today

- **Three layouts.** The plan describes one. `patchkit-tools service-check` used to enforce an older one (`records.rs`, `slots.rs`, `dsp/mod.rs`), and the template (`sdk/templates/service`) followed it; the checker now holds the layout of section 2, and the template keeps its `records.rs` as the example of a rule file.
- **The shared contract suite is good and hard to use.** `dkrt_test_support::provider_contract` has about 15 cases: load, unload and reload leave nothing, one module's unload leaves another's rows alone, a refused load leaves nothing, state survives a reload. All seven services run it. But each one
  - describes itself in a `Fixture` of about 25 fields, most of them "none";
  - repeats 20 to 30 lines that tell the suite which parts the service has, which the service has already declared in its `service!` call;
  - picks its devices with a stand-in such as `dyn_types > 0`, not with the `[targets]` of its manifest. For `lfo` that filter lets every device through.
- **The template has no contract test,** so a new service starts without one.
- **Shared and own tests are mixed.** `contract.rs` is 1,676 lines in `machines` and 844 in `fx`.
- **A failing case is one failing test** that runs everything on every device, so the name says nothing.

## 2. The layout

```text
services/NAME/
  README.md                 five answers: owns, offers, limits, firmware, needs
  src/lib.rs                docs, `mod`, `pub use`
  src/NAME.rs               the owner
  src/<noun>.rs             one concept per file
  src/<noun>/tests.rs       its unit tests
  tests/contract.rs         the shared suite, and nothing else
  tests/fixture/mod.rs      the example modules of this service
  tests/<behaviour>.rs      what only this service does
  tests/device/*.device.test.ts
  dks/module.toml, dks/src/{lib,exports,hooks,firmware}.rs
```

Where a test goes follows from what it proves. Nobody has to decide it, and no list names it.

## 3. What a service writes

`tests/contract.rs` is the same in every service but for the name:

```rust
//! The shared service contract. What this service brings is in `fixture/mod.rs`.
mod fixture;
dkrt_test_support::service_contract!(fixture::LfoFixture);
```

`tests/fixture/mod.rs` gives four example modules and what the service holds. It is a folder because cargo takes `tests/fixture.rs` for a test of its own and would need an entry in `Cargo.toml`; `service-check` names a `tests/fixture.rs`. The fixture includes the service file with `service_file!();` (`pub mod file`): the suite reads the row of its `service!` call and the guard of its owner from there. Hooks are said once in `hooks(h)`: `h.fire(name, entry)` (the suite counts the calls) or `h.elsewhere(&[names], reason)` for entries the host cannot run, one reason for any number of them.

```rust
pub struct LfoFixture;

impl ServiceFixture for LfoFixture {
    type Service = Lfo;
    // no default: does any work go on after a call? (`Work::Outlives(start)` when it does)
    const WORK: Work = Work::Nothing("every write ends with its call");

    fn modules() -> Modules {
        Modules {
            a: shape("square", SQUARE),
            a_changed: shape("square", SAW),    // same keys as `a`, other content
            b: shape("ramp", RAMP),             // another module
            refused: shape("bad", TOO_LONG),
        }
    }

    /// What the service holds, for "the same as before".
    fn state(core: &FakeCore) -> Vec<u32> { .. }
}
```

Everything else is read from what the service already declares:

| The suite needs | It reads |
| --- | --- |
| which parts the service has | the row of its `service!` call |
| its record kinds, pools and devices | `dks/module.toml` |
| the platform tables of a device | the device profile |

An exception, such as data that outlives a module on purpose, is a named method with a reason. A service with no exception writes none.

## 4. What every service gets

The macro makes one test per case, so a failure names the case, and each runs on every device of the service's `[targets]`.

| When the service has | It is checked that |
| --- | --- |
| anything | start and stop leave nothing; load, unload and reload leave nothing; another module is not touched; a refused load changes nothing. **As today** |
| anything | loading what is loaded, removing twice, and stopping twice change nothing. **New** |
| a pool | a full pool refuses by name and changes nothing; every pool is empty after its modules leave. **New** |
| record kinds | the kinds match the manifest; `check` writes nothing; damaged records are refused. As today |
| a DSP part | the words that switch a row off are sent. As today |
| state over a reload | the state comes back the same; the bytes of another version are refused. As today |
| hooks | a hook that fires inside a call never enters the owner. Today only `lfo` and a few others test it. **New for all** |

The existing cases keep their code. They get names in place of numbers.

## 5. What enforces it

`patchkit-tools service-check` checks this layout: the files that must be there, that `contract.rs` holds the suite and nothing else, and that the README has its five answers. It stops asking for `records.rs`, `slots.rs` and `dsp/mod.rs`. `check:layers` gains the import-loop count, so that the numbers of the plan come from a tool.

A service that does not follow yet is listed with what is missing. **The list can only shrink.** It starts with all seven.

The checker also asks each service file for its limits: a `[[service.resource]]` for each pool, or `[service] pools = "none"` with `pools_reason` ([module limits](module-limits.md)). The services that say neither yet are in `tools/lint/service-pools-baseline.json`, which only shrinks too.

## 6. The template

`mise run module:new -- service NAME` gives a service that passes the checker and the suite as it is: the layout above, an owner with its records and query parts, a fixture with two small modules and one that is refused, and a README to fill in ([service template](service-template.md)). The `digikit-service` skill describes the same thing.

## 7. Steps

1. `ServiceFixture`, `service_contract!`, the named cases and the new ones, in `dkrt-test-support`. The old entry stays while services move.
2. The checker and the loop count, with the list of exceptions.
3. The template and the skill.
4. `lfo` adopts it first. It is the smallest, and shows whether the fixture is easy to write. Then `fx` and `project`, in their restructure PRs. `machines`, `samples`, `sequencer` and `shortcuts` follow with theirs, and then the old entry is deleted.

*Proof:* the suite's own tests, with a deliberately faulty service for each new case, so that every case is seen to fail. No case of today is lost: the names before and after are compared. No device run.

**Payoff:** a new service gets about 20 checks for four example modules. A rule added to the suite reaches every service at once.

**Risk:** a new case may fail for a service that exists. That is a finding: it is reported, and the service is listed until it is fixed.
