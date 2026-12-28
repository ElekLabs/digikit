# Knobs and MIDI: the seam (design, 2026-12-29)

Status: proposed, no code. Made from static evidence only; nothing was run. The order and what is agreed are in [the plan](../plans/extensible-architecture.md), "Before MIDI: what the parameter review asks for".

Corrected by the facts at the end of this page: stock knobs get a small service of their own, `stock-knobs`, not a place in `machines` and `fx`. It works from the card without a flash, MIDI then does not bring `machines` along (about 120 KB in memory on DT2 and DN2, 189 KB on the Syntakt), and one owner holds all stock knobs. It needs version 2 of the store part (list, label and range of knobs that a store itself owns). Names come from a list per device in our device data, checked against the image at build, because neither short names nor NRPN numbers are unique. The Syntakt's FX track and its analog tracks stay out.

**Seam between knobs and MIDI: one design.** Read at origin/main baa6ae213b through `git show` (the main tree is behind it). Paths are under /Users/em/src/digi/digitakt2. Nothing was run. V = code read here; D = DT2 1.17 image read once, static; I = inferred.

**Facts that shape it**
- Stock CC receive is `ParameterSet::vfunc_27` 0x4003ce14 [D]. Base sets call the setter with (1,0,1) at 0x4003cf1e. Sound sets (slot 14, 0x401a442c, returns 1; Fx 0x401a4430 [I]) call slot 13, 0x4003d212: clamp, live-record lock 0x40042af0, 0x4002d7a4, then `ParameterUpdateCache` 0x400f3888 (mutex, latest value per track and code, dirty bit). No MIDI out, no key test. This corrects the memo's "CC goes to the setter".
- So the setter is not the one source of changes: it misses stock CC on Sound and Fx sets. It does see panel turns (0x4006d9bc, `Fw::store`).
- `E_HELD` copies the stock page's rule (services/machines/src/controls/held_keys.rs:1); the setter refuses nothing (finding 238 §5). services/shortcuts/src/pending_calls.rs:1-2 is key-hook deferral, not a HELD queue as review finding 4 says.
- `bindings()` walks live modules only (runtime/core/src/rs/src/package/bindings/binding_list.rs:84) [V]. A saved value holds 16 entries, 177 B (sdk/decl/limits.toml:15).
- The system package reaches firmware only through the flashed resident table (package/resident/parameters.rs) [V], so a stock store there needs a flash.
- DT2 stock short names repeat inside one owner (REV 129/131, MULT 76/84) and machine owners are unnamed [D, fw sql `params`]. Ids cannot come from image labels.

**1. Binding row.** Owner: `BindingList`.
```rust
pub struct BindingRow { source:[u8;4], target:TargetId, owner:u8 /*0: store-owned*/, layer:u8,
  target_kind:u8 /*ACTION|KNOB*/, track:u8 /*n fixed, 0xFE of channel, 0xFF active*/, from:i8, to:i8 } // knob steps; from>to inverts
```
- A saved knob entry is 14 B (11 today); the length byte already lets old readers keep it.
- The packer refuses one id in both tables.
- Unloaded module: rows are not listed, the saved value is untouched, and they return on load. No placeholder rows.
- Files: runtime/core/abi/src/binding.rs, package/bindings/{binding_list,saved_bindings,user_bindings}.rs, services/shortcuts/src/bindings. About +150 B [I]. Unit.

**2. Stock knobs.** Owner: `StockKnobs` in `machines` (sound) and `fx` (kit), as plan 4.4 decided.
- Ids are `stock/<unit>` plus an id from a new `devices/<device>-knobs.toml` (unit, id, owner class, firmware name, nth). `patchkit gen` resolves each to a code on the image; one that does not resolve fails the build.
- Labels and range are read from the firmware row. An id the device lacks answers `E_NOT_FOUND` and the row is marked.
- Store part v2 replaces v1 (two implementers):
```rust
fn row(&self, core, at:&ParameterPlace, track, out:&mut ParameterRow) -> Result<(),Status>;
fn own(&self, core, id:TargetId, track, out:&mut ParameterRow, info:Option<&mut ParameterInfo>) -> Result<(),Status>;
fn own_next(&self, core, after:TargetId) -> Result<TargetId,Status>;
fn knob_of(&self, core, code:RowCode, track:Track) -> Result<KnobRef,Status>; // Declared(place) | Own(id)
struct ParameterRow { code:RowCode, range:ParameterRange, partner:RowCode, gap:i16 }
```
- Size: 8 B a knob. DT2 sound and FX knobs are about 146 rows, so about 1.2 KB plus 0.5 KB code [I].
- Tests: unit, contract suite, one device test per device.
- Changes if a flash is planned anyway: then the system package can own it.

**3. Reverse question.** `Parameters::knob_of`, offered as `CoreApi::parameter_of(code, track) -> TargetId`. Services only; modules see no codes. About 250 B.
- No `watch`. Learn is the only user, and the midi service owns its setter-entry hook.
- A page has `PageRefresh` and the stock event, a snapshot uses `get`, an LFO reads the base each block. None needs a notice.
- Changes at the second user: it then needs three sources, not one.

**4. Held key.** A rule, no owner: `WriteGate` refuses `Write::Turn` only. 0 B of state. Unit (write_gate/tests.rs).
- This changes rule 3 of docs/design/parameter-access.md, so it is the owner's call.
- If the owner keeps the wait: `PendingValues` in `Parameters`, about 100 B bss and 300 B code.

**5. MIDI write.** Neither set nor turn: `Write::Received => [1,0,1]` beside runtime/core/parameters/src/stored_value.rs:17-22, with the import `dk_param_receive(p, track, value)` appended. It locks steps in live recording and sends nothing. About 60 B. Unit, plus one device assertion.
- Ours runs in the UI pass (about 30/s, memo); stock writes from the MIDI task. Calling slot 13 from the hook would match stock: a later probe.

**6. Bound.** `Parameters::place` reads the partner through `StoredValue` and clamps with one pure `bound_limit`, moved from services/machines/src/controls/knob_turns.rs:196-206 to `dkrt_abi::parameter`; `KnobTurns::turn` calls the same. About 120 B. Unit and packed_machines.rs.
- It holds for every `dk_param_*` write. Step locks, LFOs and stock CC still bypass it.

**ABI: one step** (step 3 below): row, saved entry, part v2, `parameter_of`, `dk_param_receive`. Every service is rebuilt; no flash.

**Order, each mergeable**
0. Unique knob id per module; `next` always ends (review 1). Unit, contract.
1. Test that a set locks no step and sends no MIDI; fix the argument names of `cf.param.fn.set_value` in ports/fw/param.toml. Device.
2. Item 4.
3. The ABI step: items 1, 3, 5, 6. Stores list no own knobs yet.
4. `StockKnobs` in `machines`: DT2, DN2, Syntakt digital tracks.
5. `StockKnobs` in `fx`.

**Not built now:** `watch`, a pending-value owner, the MIDI hooks, a list of missing rows, analog tracks, a DSP-side bound, offsets.

**Conflicts**
- The learn hook sits on a site the MIDI task reads; docs/plans/site-relay.md:182 bars that until the park gate covers the task. The CC handler waits for the same thing.
- Item 2 against "no service needs another": the MIDI module must need `machines`, because a service runs only when a module needs it (238 §6.1 [D]).
- Item 4 against plan line 470 and review 4.

**Not found, and who can**
- DN2 1.12 and Syntakt 1.42 receive paths: scout, decomp of DN2 0x40038bc6.
- Who drains `ParameterUpdateCache`, in which task, and whether setter (1,0,1) sounds like slot 13: scout xref, then an emulator probe.
- The lock lane after a recorded CC (238 §7.1, open): device probe.
- A track's filter type; `CoreApi` has only `track_type` (runtime/core/abi/src/core_api.rs:281): scout, finding 239.
- Memory of `machines.dks` with no machine module: coder, size report.
- A settings key listing, the version.toml rule for step 3, the reserved fields of `dk_binding_def`, DN2 and Syntakt name duplicates: scout.

**Decisions**
1. A value while FUNC, TRK or PAGE is held. Recommend: write at once.
   "Hold FUNC and move the controller: the cutoff moves, as with a stock CC. The device's own knob with FUNC held stays refused."
2. A mapped CC in live recording. Recommend: as stock.
   "REC+PLAY, move a mapped knob: the steps get locks. Nothing is sent back out."
3. Stock knobs in `machines` and `fx`, or in the system package. Recommend: the plan.
   "Loading MIDI also loads `machines`. The other way waits for the next flash."
4. Which stock knobs, at over 1 KB. Recommend: sound and FX first.
   "Cutoff, tune and delay time can be mapped. LFO setup and CC rows come later."
5. The bound for step locks, LFOs and stock CC. Recommend: leave it.
   "A mapped CC on END stops above START. A step lock can still cross; that step is silent, as today."
6. Mappings of a missing module. Recommend: kept, unseen.
   "Remove SHOT: its mappings do nothing. Put it back: they work."
7. The cap. Recommend: 64 per device, about 0.9 KB of the 8 KiB record.
   "The 65th learn says NOT SAVED: FULL."

## Facts looked up afterwards (static, 2026-12-29)

Static reading only; nothing in the repo changed. **[2]** = two ways (decompile plus disassembly or image bytes), **[1]** = read once, **[N]** = not found.

**1. Receive path.** DN2 and Syntakt have DT2's shape. DT2 claims hold: (1,0,1) call at 0x4003cf1e; slot 14 returns 1 for Sound and Fx (bytes at 0x401a442c/30, so no longer inferred) **[2]**. Slot 13 also writes the live parameter block at once (0x4002d7a4, 0x80003342).

| | DN2 | Syntakt |
|---|---|---|
| base / Sound / Fx `vfunc_27` | 40038a8a / 40038bc6 / 40038c6a | 40013ccc / 40013dfa / 40013e92 |
| setter | 40037326 | 40012b6e |
| Sound / Fx slot 13 | 40038e88 / 40038f78 | 40014086 / 40014176 |
| lock / block write / cache put | 4003f1ae / 4002585a / 400f5264 | 40019150 / 400a30ca / 400c03f4 |

Mark **[2]** for the DN2 and Syntakt base, **[1]** for the rest.

**2. Cache.** A 15 Hz callback of Brain's timer empties it, in the UI/main task **[1]**. Drain (callback): DT2 0x400f3976 (0x4003128a), DN2 0x400f5352 (0x4002cc7a), Syntakt 0x400c04e2 (0x40009bd8) **[2]**. It swaps buffers, then calls `ParameterSet` slot 15 per track, which writes Sound+0x14 (FX: its own block) and posts `Multiple*ParamsChangedInfo` to the same notify slot the setter uses. So (1,0,1) reaches the same value and lock **[1]**; screen and dirty state very likely, not proven. Differences: stock's value lands up to 67 ms later; the DT2 Fx setter alone has a side effect for code 148, Dual Mono (0x4003c110).

**3. Setter arguments.** 5 = record lock (calls the lock function); 6 = send MIDI (slot 25, then the NRPN or CC sender); 7 = announce change (0: writes the block directly; 1: posts `*ParamChangedInfo`, whose observer 0x40042fe2 writes it). DT2 **[2]**, others **[1]**. `ports/fw/param.toml` `sig` names them wrongly.

**4. Syntakt tracks.** Tracks 9–12 (index 8..11): no branch in receive, setter, slot 13 or block write **[1]**. FX (index 12): own CC array 0x43be16e0, own owner test (0x40013e92), block offset 0x6c4, lock only when track is 12. No other task and no analog write on receipt; interrupt 0x400a38ce later reads block 0x800021b0 for the analog frame (finding 143). Notify observers not checked.

**5. Any service.** `ParameterStore` names no service. A service reaches `object_of`, `set_value` and the descriptor table (label +0x28/+0x30, range +8/+0xc; `lfo` already reads it) through `dk_fw_` imports resolved by the card's port file, not through core imports **[1]**. No flash. Missing: listing, labels and info for store-owned knobs, since `dk_param_find/next/info` read module declarations only. `machines.dks` image+bss: 122,532 B (DT2, DN2), 188,712 B (Syntakt), before records; from `dist/` of 27 Dec **[1]**.

**6. Names.** No name table found **[N]**. The image rows give owner, long and short name, CC (+0x18) and NRPN (+0x1c) **[2]**; `parameter-table.md` covers module tables only. Rows, sound/FX (30 LFO rows are in both on DT2 and DN2, 20 on Syntakt):

| | rows | without CC/NRPN | short names used more than once |
|---|---|---|---|
| DT2 | 134/85 | 5/9 | 31/16 |
| DN2 | 180/85 | 13/7 | 30/16 |
| Syntakt | 365/72 | 13/8 | 50/21 |

Within one owner: DT2 MULT, REV, DEL, SCS; DN2 also ATK, DEC, END, LEV, MOD, RATIO; Syntakt DEL, MODE, TYPE, MULT, REV, IN. Owner+NRPN is not unique either (DT2 203/204) **[1]**.

**Wrong or must change:** stock knobs need not sit in `machines`/`fx` or need a flash: a `stock-knobs` service works from the card, given store part v2 for listing and labels.
**Also:** "about 146 rows" does not match (DT2 has 189 distinct sound+FX rows, 134 without machine rows), and ids cannot rest on short name or NRPN alone.
