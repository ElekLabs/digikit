# 259: The parts of a track, by the owners of the stock parameter rows

The owner word (word 0) of a stock parameter row says which group of knobs the row is in. The `[[part]]` entries of `devices/*.toml`
list these owners for each part of a track (`packages/device-model`). All rows below are **[D]**: read once from the MAIN section of each
image on 2027-01-02. A second agent has not checked them. Row layout: [249](249-midi-word-patch.md) and [250](250-midi-nrpn-lookup.md);
the filter type: [148](148-filter-machines.md).

## Where the rows are

The table is the port anchor `cf.param.data.descriptor_table` (`ports/bindings/reference.json`). `fw.py` shows that the parameter sets read
it:

    echo "xref 0x4020f59c --max 8" | uv run python -m tools.coldfire.fw batch - -i dt2-1.17
    echo "xref 0x401f83a4 --max 8" | uv run python -m tools.coldfire.fw batch - -i dn2-1.12
    echo "xref 0x4022d83c --max 8" | uv run python -m tools.coldfire.fw batch - --device syntakt --firmware 1.42

| Image | Address | Rows | Row bytes | Readers (examples) |
| --- | --- | --- | --- | --- |
| dt2-1.17 | `0x4020f59c` | 275 | 60 | `ParameterSet::vfunc_22` (`4003a7e8`), `SoundParameterSet::vfunc_26` (`4003b7cc`) |
| dn2-1.12 | `0x401f83a4` | 321 | 60 | `ParameterSet::vfunc_22` (`400365e0`), `SoundParameterSet::vfunc_26` (`4003753a`) |
| st-1.42 | `0x4022d83c` | 505 | 52 | `ParameterSet::vfunc_22` (`40011a48`), `SoundParameterSet::vfunc_26` (`40012d66`) |

## How to read the owners

`fw.py` reads code, not data, so this reads the rows from the extracted section (load address `0x40000400`). Words 10 to 12 of a row are
the addresses of its long name, its group name and its short name.

    uv run python - <<'EOF'
    import struct
    for image, table, rows, size in [('dt2-1.17', 0x4020f59c, 275, 60), ('dn2-1.12', 0x401f83a4, 321, 60), ('st-1.42', 0x4022d83c, 505, 52)]:
        main = open(f'out/sections/{image}/section_3_MAIN_OS.bin', 'rb').read()
        text = lambda a: main[a - 0x40000400:main.index(b'\0', a - 0x40000400)].decode('latin1')
        owners = {}
        for code in range(rows):
            w = struct.unpack_from('>13I', main, table - 0x40000400 + code * size)
            owners.setdefault(w[0], []).append((code, text(w[11]), text(w[12])))
        for owner, found in owners.items():
            print(image, owner, found[0][1], len(found), [f[2] for f in found])
    EOF

## The parts

| Part | Digitakt II | Digitone II | Syntakt | Group name and knobs that show it |
| --- | --- | --- | --- | --- |
| `track.machine` | 0 to 6, by machine | 0 to 3, by machine | 0 to 44, by machine | `SLOT .. LEV` (DT2), `SYN` (DN2), a name per machine (ST) |
| `track.filter` | 7 to 12 by filter type, and 15 | 5 to 10 by filter type, and 13 | 47 | `Filter`: `FREQ RESO TYPE`; 15 and 13 hold the envelope, `BASE`, `WDTH` |
| `track.amp` | 13 | 11 | | `Amp`: `DEL ATK HOLD DEC SUS REL` |
| `track.amp_sends` | | | 45 | `Amp`: with `DEL REV` |
| `track.portamento` | 16 | 14 | 48 | `Portamento`: `PTIM PORT` |
| `track.sends_and_drive` | 17 | 15 | | `FX`: the sends `CHR DEL REV`, and `BR SRR OVER` |
| `track.lfo1` to `track.lfo3` | 28, 29, 30 | 26, 27, 28 | 59, 60 (no LFO 3) | `LFO1`, `LFO2`, `LFO3` |
| `analog.filter` | | | 53 | `Filter`: `FREQ RESO TYPE ENV .. FPAN` |
| `analog.amp` | | | 54 | `Amp`: with `DRIVE` |

- The firmware's group of owners 17 and 15 is named `FX`. The part is not `track.fx`: that reads as the FX track, which is another
  thing. It is named after its knobs, the send amounts and the overdrive (with bit and sample rate reduction). It is one part, because
  the rows of both have one owner.
- On DT2, owners 0, 1, 2, 3, 4 and 6 have rows; owner 5 has none. On ST, owners 34 and 35 have none.
- That 53 and 54 are the analog tracks' comes from the earlier comment in `devices/syntakt.toml`; the rows do not name tracks. **[D]**
- Whether the analog tracks also have the machine, portamento and LFO owners was not read. Their parts list no such entry. **[O]**

## What a later part needs

Owners that no part lists yet, by the same read: delay, reverb, chorus, external input and the master section of the FX track (DT2 18 to
23, DN2 16 to 21, ST 49, 50 and 52), the trig page and the MIDI tracks. To add one: read its owners on each image, add a `[[part]]` with
the kind of track it is on, and add a row to the table above. `sound_knobs` says whether a sound of a track holds the values of its knobs:
device-knobs finds the knobs of the digital parts that say `true`, so check it before you write it.
