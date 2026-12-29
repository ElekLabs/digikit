# Firmware analysis

Use `uv run python -m tools.coldfire.fw` from the repository root to build,
query, and review firmware. Select a release with `-i IMAGE` or
`--device NAME --firmware VERSION`. Use `--core main` for the main OS and
`--core dsp` for the DSP.

| Firmware file to place in `firmware/` | Release directory | Main OS | DSP |
| --- | --- | --- | --- |
| `Digitakt_II_OS1.17.syx` | `dt2-1.17` | ColdFire | SHARC |
| `Digitone_II_OS1.12.syx` | `dn2-1.12` | ColdFire | SHARC |
| `Syntakt_OS1.42.syx` | `st-1.42` | ColdFire | ColdFire |

The device profiles select the instruction set for each core. Syntakt's DSP
appears as `st-1.42-peer-emac` in the Ghidra dump and SQLite image metadata.
Use `--core dsp` to query its address space.

## Generate a SHARC catalog from a SysEx

From the repository root, with the Python dependencies installed:

```sh
uv run python -m tools.coldfire.fw review --syx /path/to/Digitakt_II_OS1.17.syx --core dsp
```

Use either Digitakt II OS 1.17 or Digitone II OS 1.12. The command identifies
the stock release by hash, so the file can have any name. It extracts the
firmware, builds the SHARC database and writes
`out/firmware/<release>/dsp/review.html`. Open that file in a browser. No
Ghidra dumps or second firmware file are needed.

For paired function links, provide the second file with `--other-syx`. This
builds both catalogs and writes both review pages in their default locations.
An optional `--out` adds an alternate copy of the first review in paired mode. Add `--format json` for a
`reviews` array on stdout with one record per page, including `release`, `core`,
`cpu`, `firmware_sha256`, `peer` (null for standalone SHARC), and absolute
`database`, `html`, `tsv` and SHARC `addrmap` paths. Build progress goes to stderr. Register the
reported `firmware.sqlite` in [Workbench → Settings → Firmware symbols](ADDRMAP.md#firmware-symbols-in-desktop-settings).

A SHARC catalog has a row for every function of the database. A function is a candidate anchor when it is near an
anchor, on the voice, master or frame call path, hot in a profile or called from many places; the `tags` column
holds these reasons. The page opens with **Candidates only** on; clear it to see every function. A search says
how many matches the filter hides.

Each row also shows the name or description the function already has, with its source as a badge (`name_source`
in the catalog). The first source that has one wins (`tools/sharc_dev/sharc_names.py`):

| Source | From |
| --- | --- |
| `port` | a declared `dsp.*.fn.*` anchor of `ports/` at the entry |
| `finding` | `tools/sharc_dev/names/<image>.toml`: read by hand, in our words, with the finding |
| `observed` | the parameters the function was seen to derive state from in the emulator ([observations](#emulator-observations)) |
| `observed` | then the observed name of the function of the paired device that matches strictly (needs both releases in one run, `--other-syx` or `fw build --other`) |
| `rule` | the decoder's label |

The authoring notes name no function. They were written by AI, and nothing checked them. A function has the note
of its image, else the note of the 1.16 function with the same relocation hash (needs the `dt2-1.16` database).
The reader views give it as evidence of the kind `ai_note`, with its release and confidence
(`tools/sharc_dev/sharc_ai_notes.py`); Workbench shows it folded under **AI note**, and a search finds its text
last.

The same names go to the table `function_names`, so Workbench and `review.addrmap.json` show them. The column
`params` names the parameters whose words of the ColdFire-to-DSP frame the function loads at an exact address, so
a search for `cutoff` or `Frequency` finds the reader. A word that reaches a function through memory is not listed.
The table `frame_params` holds the frame words (offset, stride per track, parameter, page, source, mark); print it
with `uv run python -m tools.sharc_dev.sharc_params dt2-1.17`. It needs the ColdFire database of the release (and
its parameter atlas or `params` table); without it, as after a build from a SysEx alone, the catalog prints one
`no parameter table` line and has no `params`. The table `indirect_jumps` says which indirect jumps are returns,
which read a jump table with a compare bound, and which are unknown.

Search the HTML by address, name or role. **Address map (JSON)** opens the same
symbol data used by the CLI. Function links end in `#r-0x<entry>`, using the entry address shown in the review
TSV. Keep the two review paths relative to each other when moving paired
pages. If the catalogs already exist, [re-export the HTML](#find-and-open-the-output)
with the release key.

SHARC rows show a static estimate for one call of the function itself,
with loop body size, literal or symbolic trip counts, and unresolved calls.
Use `fw cost ADDR -i RELEASE --core dsp --format json` to include callees or
substitute trip counts. Values are instruction estimates. Board cycles
require a profile from hardware. [Firmware cost and symbol workflow](ADDRMAP.md#open-a-profile-hotspot)

### Emulator observations

Put files of what a run in the emulator showed in `out/firmware/<release>/dsp/observed/*.tsv`, then build the
catalog again (`fw build` or `fw review --syx`). They stay local: never commit them. A rebuild of the database
reads them again. The columns, separated by tabs, are `image`, `case`, `parameter`, `function`, `class`,
`first_ms` and `words`; [tools/sharc_dev/sharc_observations.py](../tools/sharc_dev/sharc_observations.py) defines
them, and [sharc_working_names.py](../tools/sharc_dev/sharc_working_names.py) the rules of the working names. A row counts when `image` is the sha256 of the release's firmware file
or of its DSP image; the build prints how many rows it ignored.

A first line `# run: <date>` may date a file; a file without it counts as the oldest. For the same case and
parameter the newest run wins, and rows of one run that disagree stop the build. A parameter name that
`frame_params` does not have stops it too, with the nearest known name.

A hand-read name says how a function works, an observation says what for. Both stay: when another name
wins, the observed name is an evidence row of kind `name` and a line of the page's Observed list.

The page and `x_evidence` (kind `observed`) say per function which parameters it responds to, and in which
case. `derives` means that the function wrote only values that then hold still (parameter state), `signal` that
it wrote values that keep changing. The view `x_responds` has them per case; `x_reads` holds only loads that the
code shows. A case in which no function differed is kept as an evidence row without a function. It does not
prove that nothing responds to the parameter.

## Build the databases

Extract the firmware sections and prepare the ColdFire dumps. For Digitakt II
and Digitone II, use the [Ghidra workflow](TOOLS.md#coldfire-static-analysis-and-ghidra)
to generate `out/ghidra/dt2-1.17-emac` and `out/ghidra/dn2-1.12-emac`.
For Syntakt, prepare both `st-1.42-emac` and `st-1.42-peer-emac` using the
[Syntakt Ghidra commands](findings/70-syntakt-1-42.md#analysis-databases).

```sh
uv run python -m tools.firmware.extract firmware/Digitakt_II_OS1.17.syx -o out/sections/dt2-1.17
uv run python -m tools.firmware.extract firmware/Digitone_II_OS1.12.syx -o out/sections/dn2-1.12
uv run python -m tools.firmware.extract firmware/Syntakt_OS1.42.syx -o out/sections/st-1.42

uv run python -m tools.coldfire.fw build -i dt2-1.17 --other dn2-1.12
uv run python -m tools.coldfire.fw build --device syntakt --firmware 1.42
```

These builds populate both cores for the selected releases and print catalog row
and group counts. Pass `--core main` or `--core dsp` to build a single program.
For the paired `fw build` workflow, pass `--other` with the second SHARC release.
SHARC uses the extracted DSP sections. ColdFire imports the matching Ghidra dumps.

## Find and open the output

Each core has the same layout under `out/firmware/<release>/`.

```text
<release>/
  main/                       Main OS
  dsp/                        DSP
    firmware.sqlite           Functions, analysis tables, and searchable catalog
    review.html                Browsable catalog, generated by fw review
    exports/
      catalog.tsv             Functions and evidence (ColdFire: candidates only)
      groups.tsv              Call-graph group summaries
      graph.json              Function nodes and call edges
      review.tsv              Complete review inventory, labels, and links
```

Browse each `firmware.sqlite` with a SQLite viewer or query it with `fw sql`.
Both instruction sets expose `functions`, `catalog` and `catalog_groups`.

| Program | What the database contains |
| --- | --- |
| ColdFire main OS | Functions, cross-references, strings, disassembly, decompiled C, and semantic atlas tables for descriptors, parameters and UI classes |
| ColdFire DSP | Functions, cross-references, disassembly, decompiled C, and call-graph groups for the DSP program |
| SHARC DSP | Decoded instructions, call edges, loops, memory references, function hashes, and the recovered function inventory in `function_index` |

Workbench can load the ColdFire main OS and SHARC DSP databases as symbol
sources. Browse the separate Syntakt DSP database with a SQLite viewer or
`fw sql --core dsp`. [Firmware symbols in Workbench](ADDRMAP.md#firmware-symbols-in-desktop-settings)

Run `review` for each page you want to browse. Generate both pages for paired
links, and keep their paths relative to `out/firmware/` when moving them.

```sh
uv run python -m tools.coldfire.fw review -i dt2-1.17 --core dsp
uv run python -m tools.coldfire.fw review -i dn2-1.12 --core dsp
uv run python -m tools.coldfire.fw review --device syntakt --firmware 1.42 --core dsp --all
```

Open the generated `review.html` in a browser. SHARC review pages hold the complete catalog by default and show
its candidates first. Use `--all` to show the complete ColdFire catalog. `exports/review.tsv` always contains the full
catalog. Add JSONL review labels in the core's `labels/` folder or pass
`--labels FILE`. The exporter also reads the earlier `out/atlas/labels/`
folders when the core's folder has no labels. Export any saved browser
decisions from the old page as JSONL and import them in the new page if needed.
[Review labels and browser decisions](DEVELOPMENT.md#coldfire-ui-candidate-review)

`fw` can read databases from earlier builds under `out/cfdb/` and
`out/sharcdb/`. When those paths are free, `fw build` creates compatibility
links for older tools. Existing files at the old paths are preserved.
`out/sections/` holds extracted inputs and `out/ghidra/` holds analysis dumps.
Firmware and generated output are local to the checkout.

A release's DSP database is replaced only by one that is at least as complete, because linked worktrees
share `out/`. A step that needs only the analysis tables never removes the catalog: when the database
has a catalog and was built from other analysis sources, the step keeps it, builds its own copy in
`dist/sharcdb/` and prints both paths. `uv run python -m tools.coldfire.fw build -i dt2-1.17
--core dsp --other dn2-1.12` renews the shared pair; it replaces neither database unless both are complete.

## Reader views

Both kinds of `firmware.sqlite` offer the same read-only views, so that a program never reads an inner
table: `x_function`, `x_edge`, `x_parameter`, `x_reads`, `x_responds`, `x_evidence`, `x_string`, `x_meta`, and the
full-text table `x_search`. [tools/firmware/reader_views.py](../tools/firmware/reader_views.py) defines
the columns and their version. Read `views_version` in `x_meta` first, then check that
it has no `stale` row: that row means an analysis step changed the database after the views were written
(run the command below). A part that a database lacks is an empty view with a `missing:` row in `x_meta`.

The views are at version 3. In `x_function`, `name` is bare (no `~`), `label` holds the decoder's guess where
there is no name, and `carried_from_release` and `carried_from_entry` say where a name was taken from. `mark` is
`sure` for a symbol of the image, and for a declared or written down name whose entry is marked V; every other
name is a `guess`. `x_responds` (`entry`, `parameter_id`, `case_id`, `how`, `first_ms`) has one row per case;
`how` and `first_ms` are already combined over the cases of a function and parameter.

A version 1 or 2 ColdFire database takes the command below. A DSP database of those versions names functions
from AI notes, so build it again:

```sh
uv run python -m tools.coldfire.fw build -i dt2-1.17 --core dsp --other dn2-1.12
```

A reader's test data takes the schema from the module that writes it:

```sh
uv run python -m tools.firmware.reader_views > schema.sql
```

It prints the `CREATE` statements of the views and the search table, and the row with `views_version`.

`fw build` writes the views. To add them to databases that an older version of the code built, or to renew
them:

```sh
uv run python -m tools.firmware.add_reader_views \
  out/firmware/dt2-1.17/main/firmware.sqlite out/firmware/dt2-1.17/dsp/firmware.sqlite
```

It prints one line per database, `<path>: reader views added, <seconds> s`, after about 2 s for a DSP and
5 s for a main OS database. They add about 2 MB to a DSP database and 17 MB to a main OS one.

```sh
sqlite3 out/firmware/dt2-1.17/dsp/firmware.sqlite \
  "SELECT kind, entry, id, title FROM x_search WHERE x_search MATCH '\"cutoff\"' ORDER BY rank LIMIT 20"
```

The query and the ranking belong to the reader. `x_search` is a trigram table, so a term of one or two
characters needs `LIKE`, as `MATCH` cannot find it. Keep a `LIMIT`: a term that nearly every function has, such
as `FUN_`, is ranked over all of them and takes about 0.5 s on a main OS database.

The Workbench desktop app reads these views on **Explore** (in the sidebar, under Workspace): one list of everything in a release
(parameters, DSP functions, main processor functions) that the search and the filters narrow, a page per
function and per parameter, and the profiler's DSP hotspot links. It takes the
databases that Settings → Symbols names for the release, and shows for a missing, old or stale one the
command to run.

**Catalog** on that page shows the SHARC review page of a release inside the app ([address maps](ADDRMAP.md)).

**List | Map** shows the same release as a map: one area per processor, blocks of functions that belong
together, one tile per function, with area growing with code size. A click goes into a block, then opens a
function's page beside the map with lines to its callers and calls; Escape, right click, the ← button and
the crumbs go out; the arrows and Enter do the same from the keyboard. A parameter lights the functions that
recorded emulator runs saw respond to it. Search and the chips dim what they leave out. The blocks are made
from the views alone, the same way every time (`symbols/index/code_map/grouping.rs`): a class of the symbols
with its private helpers, then the strongest call ties (up to 80 functions), then address neighbourhoods.
A block reads as its class, as its most called function and the number of others (`voice_driver +46`), or as
its address range. No AI note names a block. A name such as `dsp.stage.fn.voice_driver` reads as
`voice_driver` where that names one function (`symbols/index/short_name.rs`); the pointer shows it in full.

**Running now** measures the target while it is on ([what is measured and what it costs](INSTRUMENTATION.md)):
the map lights the functions of the last seconds, the list holds only those, and a function's page says
whether it ran and how often it was called, and from where. **Instruction share** also samples the instructions of each function,
and slows the target more. Only the main processor is measured, and only an emulator has a source today.

A processor is on the map when its database is ready. Syntakt's main processor needs only the reader views
(`add_reader_views` above). Its second ColdFire (stored as `dsp/`) is not on Explore yet: it needs the hash
of the peer image in the port file, a processor of its own in the index and the app, and its reader views.

## Query the catalog

```sh
uv run python -m tools.coldfire.fw catalog -i dt2-1.17 --core dsp --groups
uv run python -m tools.coldfire.fw catalog -i dt2-1.17 --core dsp --top 30        # candidates
uv run python -m tools.coldfire.fw catalog -i dt2-1.17 --core dsp --all --top 30  # every function
uv run python -m tools.coldfire.fw search q31_converter -i dt2-1.17 --core dsp --in catalog
uv run python -m tools.coldfire.fw sql 'SELECT count(*) FROM functions' --device syntakt --firmware 1.42 --core dsp
```

The SQLite `catalog` and `catalog_groups` tables back the query CLI and the
review export. [Firmware query command reference](TOOLS.md#firmware-query-cli-and-the-atlas)
