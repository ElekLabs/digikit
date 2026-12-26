# `machines`: owners for the numbers and the voice rows

Status: **built** (#1530). Agreed with Em 2026-12-25; all three steps built; the device runs under "Proof" passed at 45934d8cf4. Two notes from the build: the host tests of the runtime core also read and seed voice rows, so `VoiceRows` has `image`/`load` under the `test-support` feature; a suite case dropped a second service before it asks the first. Second `machines` PR; follows [machines-structure](machines-structure.md) steps 1 to 4. No change of behaviour, sound, saved data or exports.

## Today

The type numbers (`DKRT_ASSIGN`) and the voice rows (`DKRT_VROWS`) are global tables. Free functions fetch them (`st()`, `vrows()`) and any file may write any field. So:

- who changes a voice row cannot be seen from a signature;
- tests share the globals, lock each other out with mutexes and write fields directly;
- the way to free a placeholder on the DSP is written twice (`admit.rs`, `placeholder.rs`).

## After: two owners, not three

| Owner | Private state | Verbs |
| --- | --- | --- |
| `TypeNumbers` | the map, the machines planned in this boot, the map carried over a reload | `plan`, `resolve`, `holds`, `hash_of`, `number_at`, `carry`, `take_carried` |
| `Voices` | the voice rows and the ranges each voice reads | `check`, `make_room`, `claim`, `next_word`, `release`, `clear`, `park_missing`, `free_placeholders`, `row_of`, `publish` |

`Machines` holds both as fields. They never hold each other: a `Voices` method that needs a number takes `&TypeNumbers`.

Changed against section 2 of the first design:

- **No `Controls` object.** `ClickQueue` and `KnobTurns` already keep their state private, and no rule needs both. A wrapper would only pass calls on.
- **`Parking` stays its own owner** in `module_records/`. It decides over numbers, machine rows and voice rows together, so it takes `&TypeNumbers` and `&mut Voices` as arguments.

What stays outside the owners, with the reason:

- `published` and `VoiceFaults`: the MODULES reply reads them on another task, also while `Machines` is busy. They stay small shared cells with one writer each.
- `PeerVoices` (Syntakt): built in place, about 66 KB, with its own lifecycle. Its place is decided with the per-device files (step 5).
- The storage of `DKRT_ASSIGN`: device tests find it by name. `TypeNumbers` holds the only mutable reference to it. `DKRT_VROWS` has no reader outside the service, so the rows move into `Voices` and the symbol goes.

## Example

Freeing placeholders at the end of a reload. Before:

```rust
pub(crate) unsafe fn free_placeholders<C: CoreApi>(core: &C) {
    let d = vrows();                                    // global
    while k < MAX_ROWS {
        if d.row_owner[k] == PLACEHOLDER_OWNER && !type_numbers::holds(d.row_type[k]) { // global
            // the DSP words, written out here and again in admit.rs
```

After:

```rust
impl Voices {
    pub(crate) unsafe fn free_placeholders<C: CoreApi>(&mut self, core: &C, numbers: &TypeNumbers) {
        for k in 0..MAX_ROWS {
            if self.rows.is_placeholder(k) && !numbers.holds(self.rows.type_of(k)) {
                self.free_placeholder(core, k);         // the one place; `make_room` uses it too
            }
        }
    }
}

// the caller
self.voices.free_placeholders(core, &self.numbers);
```

## Files

```text
machines.rs              fields: numbers, voices, parking, clicks, turns, list, pages, ...
type_numbers.rs          TypeNumbers;  type_numbers/: carry, type_tables
voices/
  voices.rs              Voices: fields and the small methods
  voice_rows.rs          the table and its row verbs, fields private
  voice_ranges.rs        unchanged
  voice_faults.rs        unchanged
  dsp/                   impl Voices, by behaviour: admit, check, claim, lookup, placeholder
```

## Text to correct with the next real change

`runtime/core/abi/src/dsp.rs` (lines 2 and 135) still names `DKRT_VROWS`: the voice rows are `Voices`' own, and the symbol is gone. A change of that file changes `SVC_ABI`, so it waits for a change that must change it anyway.

## Host tests

Each started owner has a table of numbers of its own on the host (`type_numbers.rs`, `place`, under `test-support`): a suite case starts a second core while the first is alive. The core's host tests claim voice rows through the loader's calls (`machines_fixture.rs`). `VoiceRows::image` and `load` and `voices_mut` stay, under `test-support`: the service's own tests seed guard and table states that no run gives on demand, and the core's seed a MISSING placeholder, which needs a run-time machine type (its host device has no profile).

`published::reset` is for host tests only but stays ungated: without it in the crate the service files lay their read-only strings out in another order (the code is the same). Gate it with the next change that changes those bytes anyway.

## Steps

1. `TypeNumbers`: state private, callers pass it. `Carry` joins it.
2. `Voices`: rows private, the functions in `dsp/` become its methods, the double DSP write becomes one.
3. Tests: each builds its own owners. The mutexes, `reset()` and direct field writes go.

## Rules that must hold

- The order and the content of the DSP writes stay as they are, word by word. The pair gate word of the stereo fix (word 14) is part of a row and stays with it.
- `publish` is called at the same points.
- The rows are set up when `Machines` starts, before the first claim. Today the first use does it.

## Proof

| Level | What |
| --- | --- |
| Unit | each verb of both owners on a fresh object |
| Unit, old against new | the DSP writes recorded by the fake core for claim, release, clear, park, make room and the end of a reload: recorded on the old code first, then equal on the new code |
| Contract | the standard service suite on three devices, unchanged |
| Device | three runs: `voice-path` dn2, `machines-lifecycle` dn2, `machine-rows-and-source-page` dt2 |

Size: under 200 bytes of growth per device; no more memory, since the rows only move. A whole-diff review closes the PR.
