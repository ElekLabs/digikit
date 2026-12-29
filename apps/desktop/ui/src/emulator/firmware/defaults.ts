// What a new workspace starts with, and what the app does at its start: the Runtime and DSP ticks, whether a workspace restores its checkpoint,
// and Start emulator when the app opens. An open workspace's document holds its own choices; these are the defaults of the next one, kept in the app's storage.
import { createSignal } from 'solid-js';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import { readDspChoice, writeDspChoice } from '../../dsp/dsp-core';
import { createPrefs } from '../../prefs';

const RUNTIME_KEY = 'digikit.bootRuntime';
const LOAD_ON_START_KEY = 'digikit.loadOnStart';
const RESUME_KEY = 'digikit.resumeCheckpoint';

export function createFirmwareDefaults(storage: KeyValue, stopped: () => boolean) {
  const { readPref, writePref } = createPrefs(storage);
  const [runtime, setRuntime] = createSignal(readPref(RUNTIME_KEY) !== 'off');
  const [dsp, setDsp] = createSignal(readDspChoice(storage));
  const [loadOnStart, setLoadOnStart] = createSignal(readPref(LOAD_ON_START_KEY) === 'on');
  // on by default: a workspace opens by restoring its checkpoint when it has one, and off it always boots
  const [restore, setRestore] = createSignal(readPref(RESUME_KEY) !== 'off');
  return {
    runtime,
    dsp,
    loadOnStart,
    restore,
    chooseRuntime(on: boolean) {
      if (stopped()) return;
      setRuntime(on);
      writePref(RUNTIME_KEY, on ? 'on' : 'off');
    },
    chooseDsp(on: boolean) {
      if (stopped()) return;
      setDsp(on);
      writeDspChoice(storage, on);
    },
    chooseLoadOnStart(on: boolean) {
      if (stopped()) return;
      setLoadOnStart(on);
      writePref(LOAD_ON_START_KEY, on ? 'on' : 'off');
    },
    chooseRestore(on: boolean) {
      if (stopped()) return;
      setRestore(on);
      writePref(RESUME_KEY, on ? 'on' : 'off');
    },
    /** The launcher's one-time DSP flag wins over the saved choice for this session; only a click on the tick saves a choice. */
    useDsp: setDsp,
  };
}

export type FirmwareDefaults = ReturnType<typeof createFirmwareDefaults>;
