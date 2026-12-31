# 252. Reading card files while the sequencer plays

A probe in mantra read a 1 KB file of its data folder with `dk_files_read` while six tracks played. 6 s of sound and the note
times were compared, bit for bit, with a run that read nothing. Emulator only (DT2 1.17, DN2 1.12, DSP mode `sharc`). The probe
is not in the repository. All marks **[D]** unless stated.

| Who reads | DT2 | DN2 |
| --- | --- | --- |
| UI task, 1 read per tick | 435 reads, notes and sound equal, 1.4 ms per read, longest UI tick gap 35 ms (the same without reads) | 499 reads, equal, 1.9 ms, 35 ms |
| I/O task alone (`dk_io_post`) | equal, 4023 reads | equal, 3347 reads |
| I/O task and UI task together | notes and sound equal; 46 of 3400 reads gave wrong data, 50 gave `E_SHA` | notes and sound equal; 45 of 2638 wrong, 76 `E_SHA` |
| UI task, 8 reads per tick | not measured | a scripted track picked other steps, twice (probably its result came late, not proven) |

- `dk_files_read` uses the runtime's one staging buffer and copies from it after the store lock is free
  (`runtime/core/src/rs/src/storage/store.rs`, `read_file` and `load_to_stage`). So two tasks that read spoil each other's data.
  Keep all reads in the UI task.
- The package loader keeps no staged bytes from one UI tick to the next: a bring-up reads them in the one call that staged them
  (`runtime/core/lifecycle/src/manager/bring_up.rs` `bring_up_package`; `package/loader/payload_walk.rs` later passes take no
  body), and `live.rs` and `provider_reload.rs` stage the file again in their prepare step. Read in the source, not measured.
- Sequencer steps run in an interrupt (level 2), so a read in the UI task does not delay a note.

**[O]**
- A real card.
- A read during an upload or a stock sample load.
- The Syntakt.
- The driver waits about 3.6 s for the data of each card command, so a bad card can stop the UI task for that long.
