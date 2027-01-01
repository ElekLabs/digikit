# 250: wander, a script, in mantra: cost, size and the first pass after a pattern change

The first script mantra ships ([generator language plan](../plans/generator-language.md) step 3, smaller form; [mantra](../../modules/tool/digikit/mantra/README.md)). Measured on **DT2 1.17 in the emulator** (DSP mode zero), not on hardware; DN2 and Syntakt were not measured. Marks: [D] measured or read once, [O] open. The instruction counts came from temporary marker stores in mantra (not kept), read with `DIGI_WRITE_WATCH` (the event's instruction count), interrupts masked around each span.

## 1. Cost of a pass [D]

ColdFire instructions for one run of wander (these were measured while the run was in the UI task; it now runs as a background job in steps, section 2) (Change 25, a trig on every step, which is the most `highest` has to do):

| Steps | Hits 8 | Hits = steps |
| --- | --- | --- |
| 16 | 26,000 | 26,000 |
| 64 | 79,000 | 88,000 |
| 128 | 149,000 | 177,000 |

With 11 trigs on 16 steps: 24,000 (median of 9; a first run of 30,000 verifies the script, once, until another script runs). The spike's script cost 57,000 at 16 steps (finding 248); the choice is now one native `highest`, not loops in bytecode. Sixteen scripted tracks of 128 steps are about 2.9 M instructions for one round.

## 2. As a background job [D]

A script runs through `dk_job_post` (the sample-loader worker, priority below the UI task), in steps of 16 budget units: median 4,500 instructions a step, 17,900 at most (a track of 16 steps; 1,341 and 330 job steps counted in two runs; interrupts masked around each).

From a pass event to the publish of the mask of the next pass, playing, pattern of 16 steps at 120 BPM, a trig on every step (made 132 M instructions a second):

| Scripted tracks | min | median | max |
| --- | --- | --- | --- |
| 1 (5 passes) | 5 ms | 30 ms | 900 ms (the first pass after the claim) |
| 16 (87 masks) | 29 ms | 170 ms | 500 ms |

No mask was late: a pass is 2 s here. Posting the next job from the `done` of the last saves one UI pass a job (the runtime's tick submits after it delivers): without it the 16 tracks took 400 ms median and 830 ms at most. At 300 BPM a 16-step pass is 0.8 s, so 16 scripted tracks have little room [O].

**The long first mask [D].** A second run, with temporary log lines and counters in mantra (not kept), DT2: the claim came 4.7 s after the log's start, the job of the first pass-0 mask was accepted at once (2 block ticks after the claim), and its first step ran only in the 15th UI pass after the post: 696 block ticks, 0.46 s, then 3 steps. The UI passes came normally, so the job waited for the worker, which was running other work. The same claim made again 8 s later had its result at the next UI pass (64 ms, a slow pass). So it is work of the stock loader worker or of an earlier job in its queue in the seconds after boot, not the claim, a refused post, the stopped transport or the script; which work it is was not identified [O]. Mantra changes nothing for it: the mask in force stays until the job comes.

**While a sample loads [O].** The worker is shared with the stock sample loads and runs one submission at a time (`runtime/core/src/rs/src/worker.rs`), so from the code a job waits until the load that runs ends, and the track keeps its mask. Not measured: it is a step of the hardware check. On the Syntakt the queue runs on the runtime's I/O task, shared with the project store's jobs.

**Cost of reading the trigs.** One `dk_sequencer_trigs` call: 6,600 instructions (median of 743; 9,100 at most). It is made in every UI pass for each active track whose script reads `ctx.trigs`, besides the length that every driven track is asked for, and once more when a job comes back. A UI pass came about every 3 M instructions in the run, so it is about 0.2% of the instructions for one track and 3.5% for 16. The sequencer service has no event for a trig edit and no cheaper check (a change count), so there is nothing to wait on; adding one is a change of the service [O].

**Stack [D].** The deepest path from the job's `step`, summed from the prologues and argument pushes of the built DT2, DN2 and Syntakt objects (they are the same code): `step` 40, `script_vm_start` 32, `Interpreter::start` 292 (the loader and verifier are inlined into it), `ScriptVm::start` 316, then a leaf of at most 96 (`memcpy`): **about 800 bytes**. `ScriptVm::step` and `execute` are shallower (712 from `step`). The stock loader worker is created with a 0x4000-byte stack on DT2 (constructor `0x400f0e94`, stack `0x43176e8c`) and DN2 (`0x400f2870`, `0x42c6e278`), and the Syntakt's I/O task has 0x4000 (`runtime/core/src/rs/src/io.rs`), so the margin is about 15 KB of 16 KB, above which the runtime's flight and interrupt frames take some hundreds of bytes. A high-water read in the emulator (`DIGI_STACK_WATCH` on the DT2 worker over a run of the wander device test, so the stock's use and the script's) reached 680 bytes (stores only: a reserved but unwritten part of a frame is not seen).

**[C] The load moved to the UI task.** Mantra now loads the script at each start of a run (`script_vm_start`, a copy and a check), before it posts the job; the job only steps. So the job's `step` path above no longer holds the loader. ColdFire instructions, counted on the host: the built `script_vm` object linked alone and stepped on the emulator's CPU core **[D]**:

| Script | Copy and check | Copy, check and start (16 steps) |
| --- | --- | --- |
| 335 bytes (wander) | 5,485 | 9,299 |
| 1005 bytes | 15,913 | 19,502 |

The stack of a start is 704 bytes. A UI pass is about 3 M instructions, and the UI task has 160 KiB of stack ([finding 34](34-digikit-robustness.md)).


## 3. The first pass after a pattern change [D]

At a pattern change on the panel while playing (DT2), the pass counter starts over, and at that first pass event (pass 0) `dk_sequencer_trigs` already gives the trigs of the **new** pattern. But the mask in force then is the pass 0 mask, made while the old pattern was live: **the start of the first pass of the new pattern is shaped from the old pattern's trigs.** Mantra sees the trigs differ, makes the pass 0 mask again (the running pass goes first), and the service applies it to the steps still to come. With the script in the UI task the new first mask was published 3.9 ms after the pass event; as a job it takes the times of section 2 [O]. So step 1, and at a very fast tempo step 2, can follow the old choice. With several scripted tracks each waits for its turn (16 tracks: up to 0.5 s, section 2).

Making the first mask right from step 1 needs the trigs of the queued pattern before the switch, which the service does not give [O].

## 4. Size [D]

mantra's DT2 `.dkm` without the script and with it: image 19,420 to 33,488 bytes, bss 2,548 to 11,498 (+9.0 KB), file 24,876 to 40,384. The first build with the script was 6.8 KB larger in the image (file 49,740): `core`'s panic formatting, pulled in by slice indexing in the interpreter (finding 248 had 0.6 KB of `core`). Taking every panic of an index out (registers by remainder, the rest by checked reads) removed it: the interpreter's `execute` alone went from 7,262 to 4,210 bytes. What is left of `core` is under 100 bytes (the two division checks). An `Option` in the interpreter's static state once moved it all from bss into the image (+9 KB): its idle state must be zeros.

## 5. spiral, gravity and wander as scripts [D]

All three shipped generators are scripts. DT2 1.17 emulator, thousand ColdFire instructions a pass:

| Script | 16 steps | 64 steps | 128 steps |
| --- | --- | --- | --- |
| spiral, density 4 | 16 | 18 | 22 |
| gravity, density 4 | 21 | 45 | 76 |
| wander, hits 8 | 29 | 86 | 162 |

The C versions of spiral and gravity took 2 to 5. spiral's worst case is about 103, after its early exits (a density just below the length).

16 tracks at 300 BPM and 16 steps, from the pass event to the steps: spiral 194 ms median and 454 ms at most, gravity 180 ms and 394 ms. No mask was late.

Open: hardware, DN2 and Syntakt [O].

## Reproduce

```text
node packages/script-lang/scripts/generate.ts --check
mise run dk:dev -- --test modules/tool/digikit/mantra/tests/wander.device.test.ts --device dt2
```
