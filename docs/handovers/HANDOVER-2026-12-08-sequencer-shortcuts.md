# Handover 2026-12-08: sequencer service and shortcuts

State of the sequencer and shortcuts work on lane `seq-phase0` (branch `feat/sequencer-phase0`, draft PR #995). Designs: [sequencer](../plans/sequencer.md), [shortcuts](../plans/shortcuts.md), [site relay](../plans/site-relay.md). Evidence: finding 194.

## What it is now

- **Site relay** (built, proven on the DT2 emulator before the merge of main): policies single, chain and all; actions Continue, Return, Consumed, Retarget; UI and task sites (task sites only on park-gate tasks); relay rows ordered by `callback_order`; the level-7 table checked by patchkit. Device tests `relay-chain`, `relay-task`, `sequencer`, `sequencer-audio` (DT2).
- **Sequencer prototype**: one relay row at the trig builder call in the vector 121 interrupt (DT2 0x400d8200); a mute export (`dk_sequencer_track_mute`) and `MuteClaims`, to be replaced by the pipeline below.
- **Ports**: the builder site has per-device rules for DT2 1.17, DN2 1.12 and Syntakt 1.42 (`ports/fw/sequencer.toml`); DN2 and Syntakt are static only [D].
- **Finding 194**: second check done; claims checked against the DT2 image are [V], the save-job caller structure and the EDMA slot reasoning are corrected [C], the DN2 and Syntakt sites are added [D].

## Agreed design

- **Trig pipeline** (sequencer plan): Silence, Change, Repeat, Create, one combining rule per stage. Only Silence is built first: one skip mask per module, combined by union; no module code in the interrupt. Owners `Sequencer`, `SkipClaims`, `Silence` (a `Shared` static), `TrigPipeline::run`, `Verdict`. Later stages need callbacks, a builder-exit site, event emission and a `tick_budget` resource.
- **Shortcuts** (shortcuts plan): the shortcuts service is the one owner of key bindings; any module that wants a key combination depends on it (the sequencer service does not). Actions are declared in `module.toml` with default keys; key groups (hold a key, press any of a set); user overrides are settings of the shortcuts service (device scope); active bindings are the declared actions of loaded modules with overrides applied; dormant overrides are listed and can be cleared.
- **Settings axes** (`docs/ARCHITECTURE.md`): owner (runtime, service, module) and scope (device, project through the project service's overlay). No `Scope` type until a caller must choose.
- **Stock key combinations**: one sibling data file per device, `devices/<device>-keys.toml` (groups and `[[combo]]` rows: hold, press, context, source, evidence, mark).

## Uncommitted in the lane (for Em's review)

- `docs/plans/shortcuts.md` (new), `docs/ARCHITECTURE.md` (settings owner and scope), this handover.
- `devices/digitakt-ii-keys.toml` (38 global / 42 page or mode rows), `devices/digitone-ii-keys.toml` (53 / 47), `devices/syntakt-keys.toml` (40 / 23). Firmware first, the public manuals second; all [D] or [O], none [V]. Every existing loader skips these files (they have no `[device]`, `[digikit]` or `[firmware]`); nothing reads them yet.

## Committed, not pushed

- `09d8fa1b4` docs: sequencer plan and finding 194 second check.
- `4b71962e0` feat(sequencer): the builder site on DN2 and Syntakt.

## Waiting on the machine pause (train 4's gate)

1. Port check of the DN2 and Syntakt rules, then push.
2. One DT2 emulator run at nice 10 of `relay-chain`, `relay-task`, `sequencer`, `sequencer-audio` (`-p core/runtime-relay-tests,core/services/sequencer-tests`), owed since the merge of main with #1019 (`383725f20`).
3. PR #995 body: note that the merge commit's message gives DN2's ledger block as 2304 bytes; it is 2176.

## Next

1. Sequencer milestone 1 (sequencer plan section 7): pipeline and Silence; `dk_sequencer_skip_tracks` replacing the mute export; `State` carry of the claims; key groups and `[[shortcut]]` declarations in the shortcuts service, checked against the stock list; the track-solo module. Proof: unit tests on the owners, a DT2 emulator test (solo a track, only it sounds; unsolo and unload restore).
2. Before #995 merges: free memory on DT2, DN2 and Syntakt; DN2 and Syntakt device proof; main-task interrupt stack margin on hardware; version bump; a real-DT2 check.

## Open items

- [D] DN2: the type-9 event is a per-step event for every audio track (it goes out for empty steps too); it acts only if the per-track mailbox 0x4664c1bc + 4*track is set by an earlier type-1 handling. A `Consumed` therefore leaves the stock empty-step behaviour; no second site (finding 194 section 13). That the follow-up chain is only a voice-length timer is inferred [O].
- [D] Syntakt: track 12 is the FX track, which always takes the audio builder. Consumed on it would drop the FX track's step events. Open for step B: AND the published skip mask with a port `audio_track_mask` (Syntakt 0x0fff), or leave track 12 to the module. The sixth word is `out_time` (`*p = ticks * 0x5dc`), read only when an event came back; our hook may ignore it.
- [D] Interrupt level: the vector 121 ISR is level 2 on DT2, DN2 and Syntakt (ICR 0x79 = 2); `irq_mask` is SR 0x2700, so `publish`, `admits` and the relay sections mask it everywhere with no per-device value.
- [O] Level 7: the emulator read of the EDMA (DT2, DN2) and ICR44 (Syntakt) slots (the static reading is the default handler on all three, finding 194 section 12); Syntakt's ICR44 source.
- [O] Keys files: encoder turns (`turn:`) name encoders the LED files do not list (they list only encoder pushes); DN2's NOTE EDIT key (TRIG+KEYBOARD row); Syntakt's SONG MODE key is SOUND (code 35) per finding 70, printed name open, so its rows are [O]. Which second key each firmware view pairs with a held key is not traced: the firmware has no combination table, each view polls `key_down`.

## Follow-ups (not started)

- Split `packages/patchkit/src/devdata.rs` (956 lines) and `devgen.rs` (3,858 lines) by concept into folders, one owner per file. A pure move: merges on the moved-lines check and the test ledger.
- `packages/patchkit/build.rs`: read `Cargo.toml` with the `toml` crate (a build dependency) instead of the line scanner in `path_dependencies`.
- `sdk/sdk.toml` (near line 2560) still says module-owned settings keys are reserved and not built; the project overlay serves them. Correct the line.
- A reader for `devices/*-keys.toml` in `packages/devices` (next to `parse.ts` and `panel-keys.ts`, which already pair `<stem>-leds.toml`), checking every label against the LED file; the shortcuts service and the planner use it.
- Per-project shortcut bindings, only if wanted: the project overlay covers module settings only today.
