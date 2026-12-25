# SHOT is taken down about 55 s after a boot with DSP mode `link`

Marks: **[D]** measured or read once. Syntakt OS 1.42 (st-1.42), emulator only.

- **[D]** In DSP mode `link` a model stands in for the audio peer and never finishes SHOT's voice install. After `ACTIVATION_PASSES` passes (1800,
  `runtime/core/src/rs/src/package/loader/processor.rs`), about 55 s of emulated time after the boot, the runtime takes SHOT down and its page
  goes blank.
- **[D]** This is the backstop for a stalled peer doing its work. No product fault was found.
- **[D]** It showed when the fine words case was moved into `syntakt/second-page.device.test.ts`: the case, last in the longer file, failed 2 of
  2 runs. It is a file of its own again (`syntakt/wave-fine-words.device.test.ts`).
- For tests: a file on `secondPageRig` with `dsp: 'link'` must end before that time; use `'cold'` otherwise (`syntakt/second-page-rig.ts`).
