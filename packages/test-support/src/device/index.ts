// Everything that can start a daemon or boot firmware. A unit or contract test never imports this entry (tools/lint/rules/unit-tests-import-no-boot.yml);
// a `*.device.test.ts`, a `*.rig.test.ts` and the harness do.
export * from './session.ts';
export * from './boot-window-emulator.ts';
export * from './replay-daemon.ts';
export * from './start-emulator.ts';
export * from './daemon-owner.ts';
export * from './live-session.ts';
export * from './reusable-lifecycle.ts';
export * from './runtime-rig.ts';
export * from './test-runtime.ts';
export { usesRealDspFor } from '../test-events/dsp-usage.ts';
