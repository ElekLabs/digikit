# SHOT was taken down about 55 s after a boot with DSP mode `link` (fixed)

Marks: **[D]** measured or read once, **[C]** corrects an earlier claim. Syntakt OS 1.42 (st-1.42), emulator only.

- **[C]** The limit is gone since #1525 (`ebac4f9c42`). The install stalled for two reasons: the boot wiped the model's version word, and the
  model refused header ABI 4. A device file on `dsp: 'link'` needs no length limit. The text below is the record of the fault before the fix.

- **[D]** In DSP mode `link` a model stands in for the audio peer. After `ACTIVATION_PASSES` passes (1800,
  `runtime/core/src/rs/src/package/loader/processor.rs`), about 55 s of emulated time after the boot, the runtime takes SHOT down and its page
  goes blank.
- **[D]** This is the backstop for a stalled install doing its work. No product fault was found.
- **[O]** Why the install does not finish. From the code, `peer_window_fill` (`devices/syntakt.toml`) overwrites the model's version word at
  start-up, so the install request is never sent; the emulator session works on it. That the install can never finish is not proven.
- **[D]** It showed when the fine words case was moved into `syntakt/second-page.device.test.ts`: the case, last in the longer file, failed 2 of
  2 runs. It is a file of its own again (`syntakt/wave-fine-words.device.test.ts`).
- For tests: a file on `secondPageRig` with `dsp: 'link'` must end before that time. A file on `'cold'` is not affected as far as seen
  (`syntakt/second-page-rig.ts`).
