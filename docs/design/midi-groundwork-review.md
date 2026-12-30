# MIDI groundwork: milestone review (2026-12-29)

Static review of the first build of [the seam](midi-seam.md) (+9.4 KB, not merged), by an agent that wrote none of it. Sizes marked I are estimates. It replaces the service sizes of [the mappings design](midi-mappings.md).

## Verdict: reshape

Keep A and B. Keep C's rule, trimmed. Cut D back to what has a user. Start E again, outside the core. The 1 KB always-loaded target for all of MIDI is reachable only if E leaves the system package.

**Limit of this review.** No per-symbol sizes: my Bash allows only Git (no `nm`, no `--no-index`), and the firmware CLI did not run from my working directory. Marks: **M** = the lane's step totals from your brief, **R** = read, **I** = my estimate from source, about ±50%. Both objects exist for a real table: `runtime/core/build/package.dko.json` and `package.dko.names.json` in `the lane` and in `the main checkout` (main differs from the merge base only in tests under `runtime/`, R; whether its build is current is unchecked). Produce that table before sizing cuts.

## 1. Where the bytes come from (ranked, I)

E, 3.8 K (M), all in the package:
- `BindingList::each`: knob loops, pending knob, 25-byte `Mapping` temporaries, row 14 to 20 B: ~700 (`binding_list.rs:92-171`).
- `SavedBindings::cut`, generic over its closure, now three copies (`take_out`, `delete`, `set`), each with `parse`: ~600 (`saved_bindings.rs:208-280`).
- `entry::parse` and `entry::write`, two forms and a variable name: ~500 (`saved_bindings/entry.rs:22-92`).
- `UserBindings::delete` (new), `rebind` and `reset` generalised: ~700 (`user_bindings.rs:120-238`).
- `dkc_rebind`, `dkc_delete_binding`, `dkc_reset_bindings`, `save` (three closures): ~300, no caller.
- `Choice(Mapping)` by value and derived `PartialEq` over the name: ~300, spread.

C+D, 3.3 K (M):
- `Stores::ask` (three copies), `own_next`, four handle wrappers: ~800.
- `Knob` (carries `ParameterInfo` by value), `admit`, `find`/`next` fallbacks: ~800.
- `Parameters::knob_of` and `declared_at` (quadratic walk): ~550.
- Bound (`set`, `beside`, `bound_limit`): ~350.
- `parameter_of` chain: ~150.

No formatted refusals (R).

## 2. Without a user in this step (R)

- `own`, `own_next`: both stores answer `E_NOT_FOUND` (`services/machines/src/parameter_store.rs`, `services/fx/src/parameter_store.rs`).
- `knob_of`, `parameter_of`: learn only.
- `CoreApi::rebind`, `delete_binding`, `reset_bindings`: no service calls them; the module call is still keys only (`module_calls.rs:46`).
- Names, channel, `KnobSpan`, and key-to-knob rows, which `shortcuts` filters out (`core_lists.rs:17`).

Waiting costs one more rebuild of the `.dks` files, not a second saved form. E does not achieve "the form changes once" anyway (section 4).

## 3. Shape and budget

| Part | Loaded | Bytes | The user gets |
|---|---|---|---|
| `dk_param_receive`, `Write::Received` | always | 32 (M) | a CC lands as stock |
| A, held key | always | ~0 | lands while FUNC is held |
| C, bound on a write by name | always | ≤300 (I) | START stays below END |
| Learn router; the store answers the `TargetId` | always, at learn | ≤150 (I) | learn a module knob |
| Bindings code for MIDI in the core | always | 0 | |
| `midi`: fixed-size entries of at most 16 B, at most 64, one value per scope, sorted at refresh, binary search; edit is array work | on demand | ≤3 K code (I), 1 K data | receive, list, rebind, delete, clash |
| Learn | on demand | ≤0.8 K (I) | |
| `knob_of` in `machines` and `fx` | on demand, at learn | ~0.3 K each (I) | |
| Names: the knob's own label; a rename in a separate value read by the screen only | on demand | 0 until renamed | rename |
| Stock knobs by stock number | on demand | 0 list | cutoff and the rest |
| Screens | module | measure against `shortcut-manager.dkm` | |

- **It fits:** 64 × 14 B is 896 B in one value; `value_max` is 1024 (`sdk/decl/settings.toml:8`). The channel fits the two spare source bytes (`limits.toml:92`).
- **Stock yardstick:** the CC look-up is 226 B (0x400dab9e to 0x400dac80, finding 239 §2, derived) and stock holds 8 B per parameter (row +0x18, +0x1c).
- **The earlier 6 to 8 KB and 3.5 KB paid for:** a generic `InputPart` through the core, paged listing per module, marks in the service, two forms, a `Received` cache, `StockNumbers`.
- **Falls out first when over budget:** rename, notes, key to knob, the project layer, from/to, NRPN.

## 4. Findings (R unless marked)

1. **A stock knob cannot be saved or listed.** `Sources::target` needs a live module (`user_bindings.rs:327-334`) and `each` walks `directory.live()` (`binding_list.rs:85`). The first MIDI case is not carried.
2. **The cap of 64 is not met.** `VALUE_MAX` stays 177 per module and scope (`saved_bindings.rs:24`); a test pins 9 named mappings, after which a key rebind is refused (`a_full_value_never_gives_up_the_mapping_of_a_knob`).
3. **An unknown id can answer `E_BUSY`.** `Knob::of` swallows `locate`'s error and asks every store's `own` (`knob.rs:25-29`); a busy store's refusal wins in `Stores::ask`. The SDK promises `DK_E_NOT_FOUND`.
4. **The bound makes a two-knob write order-dependent.** `Parameters::set` clamps `Write::Base` too, so a snapshot that sets START then END lands START wrong. No test.
5. **`reset` guesses the kind.** A failed look-up means "knob" (`user_bindings.rs:193-196`), so a vanished action is now reset as a knob.
6. **Key-to-knob rows take shortcut places.** They count in `places` (`user_bindings.rs:303-316`) and in the 16-row window (`refresh.rs:34-39`), though nothing fires them.
7. **Unrelated reformatting** in the hotspot `packages/patchkit-module/src/dkm.rs`.

## 5. Does the architecture carry MIDI?

Partly. 80 files: 5 new, about 7 generated or snapshot, about 20 tests, 2 docs, the rest hand edits.
- **An SDK call** (`dk_param_receive`): 6 hand places against a target of 2 (`parameters.toml`, `order.toml`, `imports.rs`, `calls.rs`, `mod.rs`, `parameters.h`).
- **A `CoreApi` call:** 5 to 7 places each, four times. Generating the `dkc_` shim, `ImportCore` and `RealCore` forwarding from one declaration makes it local.
- **A store method:** 8 places.
- **Hotspots touched:** `tools/nx/runtime-areas.json`, `dkm.rs`.
- **E put source meaning in the core,** against `docs/ARCHITECTURE.md:160` (a MIDI service binds "without a change to a module or the core").

## 6. Steps, in order

1. **Symbol table of both objects.** 0 B, no risk.
2. **Drop E** (25b614f63b and its two followers). −3.8 K package, −320 shortcuts (M). Bindings folder, `binding.rs`, the `CoreApi` trio and shortcuts go back to main. Low risk. Proof: `mise run test:changed`, snapshots as on main.
3. **Trim D.** Keep `row` with partner and gap for C; remove `own`, `own_next`, `Knob`, the fallbacks and the `parameter_of` chain. About −2 K package and −0.8 K services (I). Files: `runtime/core/parameters/src/*`, `abi/src/provider/*`, `services/{machines,fx}/src/parameter_store.rs`, the service-suite cases. This also removes finding 3. Proof: unit, contract suite, a size report of at most 0.5 K.
4. **Design note for the `midi` mapping table** to Em, then the service on it.
5. **At learn:** `knob_of` returns the `TargetId`; the core is a router.
6. **Later, own decision:** move the key bindings onto the same table code and take `saved_bindings` and `user_bindings` out of the package.

**Do not change:** A, B, `bound_limit` as the one rule, the keys' saved form and `dk_bindings_*`, `TargetId` for module knobs, #1613.

## 7. To decide

1. **Where "one mapping" lives** (6c.13, 6c.14): in the core's list, or one model owned by the input service. Recommend the service; keys stay as they are, key to knob waits.
2. **Stock knobs:** by stock NRPN or CC number through stock's own receive, or a list on the device (at least 1.2 K plus store part v2). Recommend the number; it needs a scout and a probe, and a mapping then follows the number when the machine changes, against 6c.9.
3. **Names** apart from the entry. Recommend yes.
4. **The bound** for `set` too, or only turn and received. Recommend the latter.
5. **A project layer for MIDI now.** Recommend yes if the measured size allows.
