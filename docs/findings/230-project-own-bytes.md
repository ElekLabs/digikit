# 230: can a project carry an ID of ours in header bytes the stock firmware does not use (DT2 1.17, DN2 1.12, Syntakt 1.42 static)

Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**.
Question of the [start check design](../design/project-start-check.md): file bytes 0x1c to 0x1ff of a project slot header (finding 121 section 2: no serializer writes them,
zero in every save seen). **Status: read in the images (sections 1 and 4) and measured on the emulator on 2026-12-22, both devices, DSP off, scratch cards (sections 2 and 3).**
Not run on hardware.

## Result

**The range is free but it is not clean.** The stock firmware ignores the bytes at load and keeps them at save, so a marker survives a restart, a load, a save into
the project's own slot and a rename. But the firmware never zeroes them: the slot is serialized into one of two cached slot images that are reused without
clearing (section 3). A marker therefore **travels to other slots by itself**: into a cleared slot, into a "save as" slot and into a **new project that was made
while a marked project was open**. A service that only writes its ID when it has one would hand out the old project's ID again. A service that writes the ID of the
live project (or zeros) at **every** header save is right at each stock save; paste and clear do not pass the serializer and still copy what is in the image (section 5).

## 1. The premise **[D]**

| Question | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| Header bytes 0x1c..0x1ff zero in projects made by stock | yes: slots 0 to 6 and the live mirror (slot 0x80, sector 0x50000), after first save, save as and rename, 2 runs | the same | not run (no helper): static only |
| Serializer writes them | no: it writes +0 (magic), +4 (version 5), +8 name, +0x18 stamp, the tail magic at +0xdd9600; patterns start at +0x200. `0x400df66c` | the same, tail at +0xc4b000. `0x400e15f8` | the same shape, version 0xd, tail at +0x3a5600. `0x400ae3b0` |
| Load checks them | no: `0x400df95a` compares +0, the tail magic and +4 == 5, copies name (+8) and stamp (+0x18); no checksum | the same, `0x400e18e6` | the same, `0x400ae070` (version 0xd) |
| Loads a marked file | yes, no fault, the right name | yes | not run |

The marked card was booted and the project loaded and saved on both devices without a fault or a changed list entry.

## 2. How the marker was put in **[D]**

32 bytes `DKOWN-<slot>-0123456789ABCDEFGHIJKLMNOP` at header offset 0x100, **on the card image before the boot** (the sector of slot s at `0x58000 + s * 0x8000`
read with `readSectors`, patched, laid over as an overlay with `linkCard`), then a cold boot of that card. A poke into the running firmware is not used: finding 121
section 4 shows the buffer is not the one a poke reaches. The list below follows the marker in the header sector of slots 0 to 7 and of the mirror after each step
(`run.after`). DT2 and DN2 gave the same flags in every step of both runs.

## 3. What the firmware does with the bytes **[D]** (static, then measured)

A card save does not serialize into one buffer. `0x400f4e82` (DT2) / `0x400f685e` (DN2) hands out one of **two cached slot images** (entries of `0xdd9610` bytes
on DT2 at `0x4317b694` and `0x43f54ca4`, `0xc4b010` on DN2 at `0x42c72a80` and `0x438bda90`): entry + 0 is the slot, the data start at entry + 0xc. If no entry holds the slot,
the allocator (`0x400f4e08` / `0x400f67e4`) takes the other one, flushes it if it is dirty and **reassigns it to the new slot without clearing the data**; only the first
data word and the flags are set. The serializer then overwrites everything it writes and leaves the rest as the entry's last occupant had it. The mirror (slot 0x80) is
saved the same way; its header showed a stale marker in run 2 (inferred to be the entry's last content). **[C]** Finding 121 section 4 (the save buffer `0x4099d698`): that address is the autosave and boot arena (callers
`0x40030c9c`, `0x400c0d90`); a card save uses the cache entries.

| Action (the marked project is M3 in slot 3, or M1, M6 where the second run marked 1, 3 and 6) | DT2 | DN2 | Run |
| --- | --- | --- | --- |
| Restart (cold boot of the marked card) | kept | kept | 1 |
| Load the marked project | kept (a load writes no slot) | kept | 1 |
| Load, then save into its own slot | kept | kept | 1 |
| Rename the current marked project | kept | kept | 1 |
| Rename a marked project that is not current | not run **[O]** | not run | |
| Save as into an unused slot (marked project open) | gone | gone | 1 |
| Save as into a used, unmarked slot, an unmarked project open | gone | gone | 2 (C) |
| Save as into a used, unmarked slot, the marked M1 open | copied from the open project (M1) | the same | 2 (D) |
| Paste into an unused slot | copied from the source | the same | 1 |
| Paste into a cleared slot | copied from the source | the same | 1 |
| Paste into a used slot | copied from the source | the same | 1 |
| Clear an unmarked slot while M3 was cached | **copied from X**: the cleared slot got M3 and the stamp of slot 3, the name "NEW PROJECT" | the same | 1 |
| Clear a marked copy (slot 6) | gone, and the stamp is zero | the same | 1 |
| Clear a marked slot (M1) | kept, the stamp became that of slot 4 | the same | 2 (F) |
| Delete | no change seen in the slot header: not shown **[O]** | the same | 1, 2 |
| NEW project after M3 was loaded, saved into an unused slot | gone | gone | 1 |
| NEW project after M3 was loaded, saved into slot 3 (M3, its entry still cached) | **kept: M3** | the same | 2 (A) |
| NEW project after M1 was loaded, saved into the marked slot 6 | **copied from X: M1** (the project open before), M6 is gone | the same | 2 (B) |
| NEW project, saved into a used unmarked slot, M1 had been open | **copied from X: M1** | the same | 2 (E) |
| Live mirror (slot 0x80) after a load or after CREATE NEW | zero in run 1, M1 in run 2 (the entry's last content) | the same | 1, 2 |

**The inheritance question: yes, a new project can inherit the marker of the project open before, but only sometimes.** Whether it does depends on which of the two
cache entries the save gets and what the entry held last, which the user cannot see: the same two steps gave "gone" (run 1, slot 7) and "copied" (run 2, slots 6 and 4).
A "new project saved into the marked slot" also keeps the old marker when that slot's entry is cached (run 2 A). A clear leaves the header's unused bytes **and the stamp**
as the entry had them (it only writes the name and the record; `0x4004234e` leaves +0x18). **[C]** Finding 229 section 4, row 1 ("the stamp becomes that of the blank
project"): that held because the entry's last content was a blank project; with a marked project cached the cleared slot took that project's stamp.

## 4. Where the service writes and reads the ID **[D]** (static; not built)

| | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| Header save site (6 bytes, `move.l #0xbeefbace,(A3)`, whole instruction) | `0x400df932` | `0x400e18be` | `0x400ae674` |
| In the serializer | `0x400df66c`; the site runs when flag bit 6 (D4) is set; the card save, the arena callers and the boot container pass -1, `0x40041b52` passes a variable | `0x400e15f8` | `0x400ae3b0` |
| Registers at the site | A3 = file image (the cache entry's data, or the arena for the callers below), D4 = flags, A2 = progress, D5 = third argument; the project is the global `cf.project.value.project_ptr` | the same | the same |
| The slot of the entry | `*(A3 - 0xc)`, valid when A3 is a cache entry's data (DT2 `0x4317b6a0`, `0x43f54cb0`; DN2 `0x42c72a8c`, `0x438bda9c`) | | not read **[O]** |
| Card write after the site | yes: the card save wrapper `0x40043a30` calls the serializer at `0x40043ade` and the write `0x400f5150` at `0x40043b08` | `0x40040190`, call at `0x4004023e`, write `0x400f6b2c` | not read **[O]** |
| Other callers (the same site runs) | arena: `0x40030ccc`, `0x400c0e08`, `0x400c0e5a`; `0x40041b52` | `0x4002c6c4`, `0x4003e248`, `0x400bb438`, `0x400bb48a` | not read |
| Header load site (6 bytes, `move.l #0xbeefbace,D0`) | `0x400df99c`, A3 = file image, A4 = project; loader `0x400df95a` | `0x400e1928`, loader `0x400e18e6` | `0x400ae0b2`, loader `0x400ae070` |
| Load callers | card `0x400f521c` (call `0x400f52bc`), memory `0x400e1140` (from `loadProjectFromMemory` `0x40043f74` and the boot restore `0x400c0d90`) | `0x400f6bf8`, `0x400e2be6` | not read |

- **Write site: the header save site.** It runs for the card save of the real slot, for the mirror and for the arena autosave, before the card write of the same call.
  The hook writes 32 bytes at A3 + 0x100: the ID of the live project, or zeros when it has none. It does not need the slot, and because it overwrites every time the stale bytes of section 3 cannot
  stay. It also stamps the arena, so the boot restore (loader through `0x400e1140`) knows the live project's ID before any slot is read.
- **The save exit hook we have (`0x40043b1e`) is too late to write the file**: the card write is already done there. It is the place to notice a save.
- **Read site: the header load site**, A3 + 0x100, for both card loads and loads from memory. A load of a file with zeros gives "no ID".
- **A new project** must clear the service's "current ID" when it starts (the new-project path calls `initializeNewProject`; the setter or the slot byte -1 shows it), so that its first save writes zeros or
  a fresh ID and never the previous one.
- **Paste and clear do not pass the serializer**: a paste copies the whole record (two slots then hold one ID: a duplicate is a copy), a clear leaves the entry's stale bytes (a cleared slot can carry another project's ID and stamp).
  The existing paste and clear exit hooks are the place for them; the clear needs an own card write to zero the bytes **[O]**. A start check must treat an ID seen in two slots as ambiguous.

## 5. Other ways a project is copied or converted

| Path | What the image shows **[D]** | What only hardware shows **[O]** |
| --- | --- | --- |
| Format versions | the loader reads only +0, +4, +8, +0x18 and the tail; the converters (from 3 and 2) act on pattern and kit records (`0x400de220`, `0x400de420`); the container upgrade at boot (finding 14) acts on the arena. An older file has zeros there: "no ID" | whether a later Elektron version uses the range |
| Load from memory | `0x400e1140` runs the same loader (same site); callers `0x40043f74` (from `0x400ce2ae` in ProjectCache code, `0x400d45c4` a 5 kB function not traced) and the boot restore | what triggers `0x400d45c4` |
| +Drive and Transfer | the Data API routes read and write card sector ranges by path (finding 138); the serializer is not on that path, so a project written over USB keeps its bytes | whether an upload is checked or reloaded afterwards |
| Overbridge | strings `OVERBRIDGE` and `OVERBRIDGE SYNC` only; no project handler found | everything |
| Power loss inside a save | the write is one `0x400f5150` per slot | whether a cut leaves the header and the data from different saves |

## 6. Risks for a user who goes back to stock firmware **[D]**

- Stock loads and saves a marked project and keeps the bytes (sections 1 and 3): nothing breaks.
- Stock then **spreads the ID** (paste, clear, save as, new project after a load). Back in digikit, a cleared, pasted or new project may carry another project's ID, and the data of one project could attach to another.
  The pairing must use ID, name and stamp together and treat an ID in two slots as a copy; a lone ID match is not enough.
- A firmware update that uses the range would overwrite the ID: a project without an ID falls back to the rule of the design.
- A project written by stock never has an ID until digikit saves it once.

## 7. What only hardware can show **[O]**

The same run on a real device (the cache entries and the allocator are firmware code, so the same result is likely); delete (the slot header after a delete did not change in the card
overlay, which may mean the erase is not exported); a rename of a marked project that is not current; a clear of several projects; the Syntakt (serializer and sites are
read, no run); Transfer and Overbridge handling of a project.

## How it was run

Two scratch device tests, kept in `out/scratch/own-bytes.device.test.ts` and `out/scratch/own-bytes2.device.test.ts` (not committed; copy to
`services/project/tests/zz-own-bytes.device.test.ts` while running, delete after). They use `digikit/debug` only, the helpers of
`tests/regression/runtime/project-kit.ts` and a delete, CREATE NEW and used-slot save written inside the test (a used slot asks to replace before the name editor). The log path must be absolute.

```text
# once per device, as in finding 229 (cached tasks)
node tools/nx/nx.mjs run core/services/project-tests:test-device--project--dn2 --command=true
# per device (both can run at once; DIGI_DEVICE=dt2 likewise)
DIGI_DEVICE=dn2 DIGI_PATCHKIT_LIVE=1 DIGI_EMU_DSP=zero OWN_LOG=$PWD/out/scratch/own-dn2.log \
  DIGI_DECLARED_ARTIFACTS=pack:debug,port,port-test,wasm DIGI_DECLARED_PATCH_SETS='*' DIGI_RECORD_PATCH_SETS=emulator \
  node tools/devtools/emu-slot.mjs -- pnpm --filter @digi/regression test:runtime ../../services/project/tests/zz-own-bytes.device.test.ts
```

Run 1 (marker in slot 3: restart, load, saves, rename, paste, clear, new project) took about 80 minutes of wall time on a busy machine, run 2 (markers in 1, 3 and 6:
new projects and save as into used slots) about 60. Static reads: `uv run python -m tools.coldfire.fw decomp|disasm|callers -i dt2-1.17|dn2-1.12|st-1.42 ADDR`.
