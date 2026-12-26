# Project data without a need of `project`

Status: proposed 2026-12-26, for Em. Worked out with the session that built the record part (#1524). Rule behind it: no service needs another one (plan, 4.5).

## Today and after

```text
today:  fx  ->  project  ->  .dkp
after:  fx  ->  system  <-  project  ->  .dkp
```

Today `fx` registers its part of the project file with `project`, so no effect loads without `project`, and a reload of `project` reloads `fx`. After, `fx` registers with the system. `project`, when it is loaded, takes the registered parts from there. **The file, its layout and the values in it do not change**, so nothing is converted.

## Who does what

| | Owns | Does not know |
| --- | --- | --- |
| `fx` | what its bytes mean | files, slots, that `project` exists |
| system: `ProjectParts` | who registered which part (tag, reserve, callback), and which service carries them now | the bytes, slots, formats |
| `project` | the 16 KB image, the file, when a project is saved or loaded | what is in a part |

```rust
impl ProjectParts {
    fn register(&mut self, owner: ConsumerId, part: Part) -> Result<(), Status>;   // any time, any order
    fn withdraw(&mut self, owner: ConsumerId);                                     // when the service leaves
    fn carry(&mut self, carrier: ConsumerId);                                      // project arrives
    fn parts(&self) -> impl Iterator<Item = &Part>;                                // project, at a save or a load
}
```

Files: `runtime/core/src/rs/src/package/project_parts.rs`, with `project_parts/tests.rs`. `services/fx/src/knobs/project_link.rs` keeps its trait and changes only whom it calls. The four calls keep their names' meaning and move from `sdk/decl/imports/project.toml` to the system's.

## What happens when

| Case | Result |
| --- | --- |
| `fx` starts first, `project` later | no order needed: `project` finds the part and sends "installed" |
| `project` not loaded | effects play; the calls answer "no project"; values are not kept |
| `project` unloaded while playing | effects play on; a window into its image is dead from the start of the detach |
| `project` loaded again, same project still open | the knobs as they are now stay, and the next save writes them |
| `project` loaded again, another project open | the values of that project's file |
| `fx` unloaded | its bytes stay in the file, as today |
| `fx` or `project` unloaded during a save | waits until the save is done |

## What must stay as proven in #1524

All or nothing for each effect. The part is asked at once, on the save path, before the image is frozen, for the project being saved. Nothing writes the file earlier. The reserve of the 16 KB. A part of an unknown version stays untouched.

## Tests

| Level | What |
| --- | --- |
| Unit | `ProjectParts`: register, withdraw, carrier comes and goes, each order |
| Contract | the standard service suite, for `fx` with and without a carrier, and for `project` with and without parts |
| Integration | real files: `fx` loaded, `project` unloaded and loaded again, no reload of `fx`, values of two kits kept; a file saved by #1524 reads the same, byte for byte |
| Device | one on DT2: the same with a save and a load; and a stock save made while `project` was away, after which the older `.dkp` is not taken for the newer project |

`service-check` then refuses a service that needs another one.

Size: under 500 bytes in all [estimate].
