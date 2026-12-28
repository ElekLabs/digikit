# The initialised state of a changed DSP is the same on every run, so it is stored

A firmware whose DSP section differs from the base's ran that DSP from raw reset to idle before each cold boot. The result is now stored once per distinct input ([emulator README](../../packages/emulator/README.md) "Stored initialised DSP states").

## Exactness (**[D]**, one machine, one run each)

DT2 1.17 and DN2 1.12, each with `core/dsp-link`, `core/expansion` and `core/fx` applied, booted by a daemon with `firmware.load {start: cold}`, no card. Three boots per device: two with empty snapshot stores, then one with the first store after its ready pair was removed (only the stored DSP state left).

| | DN2 | DT2 |
|---|---|---|
| Stored entry of the two fresh runs | identical bytes | identical bytes |
| `digi-audio-m5.snap` and `.snap.dsp`, fresh, fresh, reused | identical bytes | identical bytes |
| Boot instructions, DSP frames (all three) | 843736338, 4729 | 991236366, 6329 |
| After `step 20000000`: status (instruction counts, DSP tier counts, frames) and OLED | equal | equal |
| Entry size | 5.6 MB | 5.8 MB |

The only status fields that differed are host CPU times (`dsp_tiers.worker_cpu_s`, `dsp_cpu_per_audio_s`).

## Time (**[D]**, busy machine)

| DSP start (`boot.dsp_start_seconds`) | DN2 | DT2 |
|---|---|---|
| Fresh | 154 s, 109 s | 5.9 s, 6.3 s |
| Reused | 0.22 s | 0.63 s |
| Load average (1 min) during the boots | 44 to 138 | 116 to 133 |

The DN2 load went from 175 s and 130 s to 26 s. The load average was far above the core count, so the absolute times are not a benchmark. In the workbench on DN2 1.12 the DSP start was measured at 79.5 s of an 88.7 s boot: that part is what reuse removes.

## The key (**[D]**)

An entry is named by the bytes of the loaded core library, the host engine's sources and target, the Cranelift version and the boot's inputs; the [README](../../packages/emulator/README.md) "Stored initialised DSP states" lists all of it, and what is not in it. The ready pair's core identity (image, image digest, transpiled-source digest, generator version) is not enough here: a rebuilt library, or an edit of the hand-written code in `sharc-gen/src` or `sharc-core-lib`, keeps it. **[O]** The ready pair and the checkpoints still use that identity.

One DN2 1.12 pair of cold boots with this key (stock, runtime set, busy host): the fresh load reported `dsp_start_reused` false (DSP start 104.7 s), the second, with the first ready pair removed, true (0.55 s), with equal instruction and frame counts and one entry. Hashing the 58 MB DN2 library took 220 to 280 ms.

PGO training never starts from a stored state: `coupled-run` and the app's `--pgo-train` pass no store.

## Open

- **[O]** A second check against the image bytes has not been done.
- **[O]** A first boot after a change of the DSP section, the core or the host engine still pays the whole initialisation.
