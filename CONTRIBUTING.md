# Contributing

## Before you start

Read [README.md](README.md) (setup), [docs/LAYOUT.md](docs/LAYOUT.md) (who owns what),
[docs/TESTING.md](docs/TESTING.md) (tests and commands) and
[docs/MODULE-AUTHORING.md](docs/MODULE-AUTHORING.md) (modules).

[docs/PRINCIPLES.md](docs/PRINCIPLES.md) says what the project values, and
[docs/ENGINEERING.md](docs/ENGINEERING.md) how that applies to a change. Reviews check against both.

## Never commit

- Firmware (`*.syx`) or anything derived from it: `firmware/` holds the images and
  is ignored; `out/` (sections, snapshots), `apps/web/.local`, card images.
- Users' sample audio.
- Secrets.

A module never contains firmware bytes ([modules/README.md](modules/README.md)). Cite only
public manuals for the SHARC+ ([docs/sharc/SOURCES.md](docs/sharc/SOURCES.md)). Do not name,
copy or quote the vendor DSP toolchain or its files.

## Sources and licences

In the module's README, say where sounds, curves, tables, presets and ported code come from, how you measured
them and their licence. Code with no licence or permission cannot be merged. Name the source: "a classic synth"
is not enough.

## Results

Reverse-engineering results go in `docs/findings/`, one file per topic, indexed from
[docs/FINDINGS.md](docs/FINDINGS.md). Marks: **[V]** verified here, **[D]** measured or
read once, **[O]** open, **[C]** corrects an earlier claim. A second person checks a
finding against the image bytes before it is **[V]**. Handovers (`docs/handovers/`) carry
state and next steps, not results.

## Branches and pull requests

- Work on a branch. `main` takes changes through a pull request; a maintainer puts it in the merge queue once
  CI is green and its review threads are resolved. `main` cannot be force-pushed or deleted.
- From a fork, change one module in one PR.
- Put a module and shared code (runtime, services, SDK, ports, devices, packages, tools, apps, config, tests) in separate PRs.
  CI refuses a mixed PR from a fork.
- Agree a change of shared code in an issue first.
- Do not remove a module unless that is the purpose of the PR. List every deletion in the description.
- A maintainer allows an exception with the label `agreed-scope` or `module-removal`.
- Keep moves and renames, helper extraction and behaviour changes in separate commits.
- Keep the PR description short, in plain technical English. Say what was verified.

## Checks

- While you work, run the tests for the code you changed (pytest on the test file; see
  [docs/TESTING.md](docs/TESTING.md)).
- Before a PR, run `mise run verify`. It checks the hooks, the fork's base, commit messages and PR scope, then
  runs level `test`, with no firmware.
- For a changed module, also run `mise run module:check ID`. For a machine or effect, attach the result of the
  [DSP baseline](docs/INSTRUMENTATION.md#dsp-baseline-of-a-module).
- Maintainers run the device gate `mise run test:all` before the merge. Run `mise run test:full` only after
  changes to the generated SHARC core.
- New Python files are covered by ruff through `[tool.ruff] include` in `pyproject.toml`. Add typed files to
  `[tool.mypy] files` in `pyproject.toml` where practical.
- Python tools go in the owner's package under `tools/` (docs/LAYOUT.md); run them with `uv run python -m tools.<owner>.<module>` and never change `sys.path`.
- PCM pins in `tests/scenarios/*.json` and the SHARC golden hashes change only with the
  maintainer's approval and a stated reason.

## Hardware

Patched firmware has been flashed to and runs on a real Digitakt II, Digitone II and Syntakt.
Flashing is at your own risk. Before you flash a change:

- Show that it works in the emulator first.
- Run `mise run patch:preflight` on the image, and flash it only if it prints `PREFLIGHT OK`.
- Keep the stock `.syx` of your device's version and know the
  [recovery steps](docs/PATCHING.md#recovery).

Checks that only a real device can prove are in [docs/HARDWARE-CHECKS.md](docs/HARDWARE-CHECKS.md).

## Agents

[AGENTS.md](AGENTS.md) holds the same rules and the agent workflow (lanes, roles).

## License

AGPL-3.0-or-later with additional terms in [NOTICE](NOTICE). See "Licence" in
[README.md](README.md).
