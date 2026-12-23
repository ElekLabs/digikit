# lfo service

A service of the digikit runtime that lets a module add LFO waveforms. A module's `lfo_shape` records (32 samples and a 4-character name) become values of the LFO WAVE parameter:
the service gives each shape key a wave number (7 up, as many as the device's table has, always below 0x80), the samples go to the image's table of added waves (`core/lfo-table`, which the LFO tick reads), and the MOD page shows
the name and a picture of it. It follows the layout of `services/shortcuts` (read its README for the pattern); the plan is [4.6 of the extensible architecture](../../docs/plans/extensible-architecture.md)
and the structure is [lfo-structure](../../docs/design/lfo-structure.md).

## Owns

The record kind `lfo_shape` (80 bytes: key, name, 32 samples). The wave number of each shape key, kept across boots in the settings key `lfo.shapes`. The shapes that are kept (`SHAPES`),
their pictures for the MOD page (`GRAPHS`) and the maximum of the three WAVE rows of the parameter table (a field of `WaveRange`). One consumer per wave number.

## Offers

A module's `lfo_shape` record becomes a value of the WAVE parameter. `Q_LIST` lists every shape that a module keeps (key = wave number, body = name). `shape_rule::validate` is
the rule `patchkit-tools records --problems` runs on a built module.

## Limits

The pool `shapes`: the rows of the platform table `lfo_waves`, at most 32 for the format and what the device's table has (`[limits] lfo_waves`). A module has 1 to 8 shapes with
a name of four printable characters, distinct in their first three (the short formatter shows three), and samples that are not flat. The numbers stay below 0x80 (finding 149).

## Firmware

The UI-task hooks of the MOD page (`cf.lfo.hook.wave_name`, `wave_name3`, `graph_vec`: `dks/src/hooks-ui.s`), and the RAM copy of the parameter table, where the
maximum of the three WAVE rows is written (the anchors of `ports/fw/lfo.toml` and `param.toml`). It writes no row of the stock table and nothing in the LFO tick.

## Needs

The services `rows` (the parameter table and its rows) and `bitmap` (the tile store and its handshake), the platform table `lfo_waves` of `core/lfo-table` (without it the service
does not start), and the core's settings for the sticky map.

## Layout

```text
src/lib.rs             docs and `mod` lines
src/lfo.rs             the owner `Lfo`: `Provider` (`start_in`, `settle`, `detach`), `Records` (`check`, `apply`) and `add_shape` (decide, take, publish)
src/query.rs           the `Query` part: `Q_LIST`
src/shape.rs           the shape types and limits that every part imports: `Shape`, `ShapeRecord`, `SAMPLES`, `NAME_LEN`, `MAX_SHAPES`, `RANGE`, `shape_index`
src/wave_numbers.rs    `WaveNumbers`: the number of each shape key (`settle`, `number_of`, `provides`), `SETTING`
src/waves.rs           `Waves`: the service's rows of the platform table `lfo_waves` (`open`, `put`, `release`, `consumer`)
src/shape_table.rs     `ShapeTable`: the shapes that are kept (`keep`, `free`), and the lookups the hooks make without it
src/shape_pictures.rs  `ShapePictures`: the published pictures (`publish`, `retract`), and the hook's `lookup`
src/picture.rs         `draw`: the four tiles of a shape, and the interpolation behind them (no state)
src/wave_range.rs      `WaveRange`: the WAVE maximum (`check`, `follow`)
src/shape_rule.rs      the rule every shape module meets (`validate`, `check_set`); also run by patchkit
dks/                   the service file: `lib.rs` (the `service!` call), `hooks.rs` and `hooks-ui.s` (the UI hooks of the MOD page)
tests/contract.rs      the shared service suite (one test for each case, on each device of `[targets]`)
tests/fixture/mod.rs   what lfo gives the suite: three example shape modules, its state, its hooks (compiles `dks/src/lib.rs` by path)
tests/file.rs          the service file: the records part is adopted, the row reaches the object through the owner guard
tests/                 host tests over `FakeCore`: `state.rs`, `records.rs` (settle, check, apply, detach, the range, the lookups), `pictures.rs` (`picture.rs`, `shape_pictures.rs`), `shape_index.rs`, `validate.rs`, `query.rs`, `support/`
```

The parts import `shape` and nothing of each other; `lfo.rs` is the one file that knows them all. The service has no `records.rs`: its `Records` part sits in `lfo.rs`, as `Provider` does.

## State that is not in the owner

Only what an interrupt, an assembler hook or a device test reads by symbol stays a named static, and its owner is the only writer.

| Static | Reader | Writer |
| --- | --- | --- |
| `shape_table::SHAPES` | the UI lookups and hooks (owner, name, unipolar, samples) | `ShapeTable::keep`, `ShapeTable::free` (UI task) |
| `shape_pictures::GRAPHS`, `MASK` | the graph hook of the MOD page | `ShapePictures::publish`, `ShapePictures::retract` |

The hooks read these without entering `Lfo` (the suite's hook case asserts it). The WAVE range has no such reader, so it is a field of `WaveRange`; the stock addresses it writes come from the file's
words `DKRT_LFO_FW` (on a host, `lfo::HOST_FW`, which a test sets before the service starts).

A start does not clear these statics: the shapes and pictures of an earlier copy are withdrawn by the lifecycle (each module's unload frees its shapes and retracts its pictures before the service
stops), not by `start_in`. A test that starts the service twice in one process leaves them empty itself (the suite does after every case). The tests of the crate that call the table or the pictures
directly share the two statics, so each takes a lock; the owner itself is one per test.
