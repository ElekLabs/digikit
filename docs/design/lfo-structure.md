# The structure of the lfo service

Status: **agreed with Em, 2026-12-21; being built.** PR 3f of the [extensible architecture plan](../plans/extensible-architecture.md). Read in the code at the head of PR #1353; nothing was run.

## 1. What is wrong today

The service is small (about 1,100 lines) and works. Its shape hides that.

- **8 of 9 modules import each other in a loop, and nearly all of it has one cause:** the constants (`SAMPLES`, `MAX_SHAPES`, `RANGE`, `SETTING`, `NAME_LEN`) sit in `records.rs`, which imports everything else. Seven files import `records.rs` only for them.
- **The owner `Lfo` holds the numbers. Three statics hold the rest:** the shapes, their pictures and the range of the WAVE knob, each changed by free functions.
- **`graph.rs` does two things:** it draws a picture and it stores and publishes pictures.
- **Loading a shape can fail after it is visible.** `Records::apply` publishes the wave, the shape and the picture, and then calls `sync_range`, which can still refuse. The check step normally catches it first, but the order is wrong.

## 2. The owners

```text
              Lfo  (settle, add a shape, remove a module's shapes)
   ┌─────────────┬────────┴────┬───────────────┬────────────┐
WaveNumbers    Waves      ShapeTable     ShapePictures   WaveRange
   └─────────────┴────────┬────┴───────────────┴────────────┘
                       shape (types and limits)
```

| Owner | Owns | Verbs |
| --- | --- | --- |
| `WaveNumbers` | which number each shape key has, across boots | `settle`, `number_of`, `provides` |
| `Waves` | the rows of the platform table the LFO plays (as today) | `open`, `put`, `release`, `consumer` |
| `ShapeTable` | the name and samples of each loaded shape | `keep`, `free`; readers `shape`, `name_into`, `highest` |
| `ShapePictures` | the published pictures | `publish`, `retract`; reader `lookup` |
| `WaveRange` | the highest value the WAVE knob reaches, and the stock value to put back | `check`, `follow` |

`picture::draw(samples)` is a plain function from samples to tiles.

**Two statics stay.** The firmware's UI hooks read the shapes and the pictures while the owner may be busy, so `SHAPES` and `GRAPHS` keep their place behind `ShapeTable` and `ShapePictures`. Only the owner has the methods that write. The WAVE range has no such reader and becomes a field.

## 3. Loading a shape

```rust
fn add_shape<C: CoreApi>(&mut self, core: &C, module: ConsumerId, record: &ShapeRecord) -> Result<(), Status> {
    // decide
    let number = self.numbers.number_of(core.boot_index(), record.key())?;
    self.range.check(core)?;                                    // moved up: it was the last step

    // take: a refusal puts the replaced module's wave back
    self.waves.put(core, number, module, record)?;

    // publish: cannot fail
    self.shapes.keep(number, record);
    self.pictures.publish(number, &picture::draw(record.samples()));
    self.range.follow(core, self.shapes.highest());
    Ok(())
}
```

A wave that cannot be put back for the replaced module is logged. Today that error is dropped.

**Safe to repeat.** Adding the same shape twice, or removing a module twice, leaves the same state as once. A test does both.

## 4. Files

```text
before                     after
lfo.rs       213           lfo.rs              the owner and its verbs
records.rs   197           shape.rs            Shape, ShapeRecord, SAMPLES, NAME_LEN, MAX_SHAPES
validate.rs  110           shape_rule.rs       the rule patchkit also runs (service-rules calls `validate`)
shapes.rs    149           shape_table.rs
graph.rs     182           picture.rs          drawing only
                           shape_pictures.rs   storage and the hook's lookup
wave.rs       92           wave_range.rs
waves.rs     102           waves.rs
route.rs      16           wave_numbers.rs     RANGE, SETTING, the numbers; `shape_index` moves here
query.rs      40           query.rs
```

`dks/src` gets the names of the [standard service](../plans/extensible-architecture.md) (4.6). The README gets the five answers.

## 5. What does not change

The record format, the settings key `lfo.shapes`, the wave numbers, the pictures and the hooks. A user notices nothing.

## 6. Tests

First, for what has none: a range that refuses leaves no wave, shape or picture; a replaced module whose wave cannot be put back. The existing tests stay. The names they import move with the code.

*Proof:* `moved-lines` and `objdiff` for the moves, host tests for the two changes. The LFO device tests run in the shared device run.

**Measures:** import loop 8 of 9 to none; free functions that change state from 6 to none; at most +2 KB of code (it is +932 bytes).

**Not here:** anything for the extra LFO. The service is built around the stock LFO's one row set, and that stays until Phase 4 needs otherwise.
