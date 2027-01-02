// What the Profile and Calibration tabs share (SidePanels.tsx builds one): whether a calibration run is playing (the Profile tab does not read while
// it does) and the calibration kept per device. No module state: the app's calibrations are an argument.
import { createSignal } from 'solid-js';
import type { ActiveCalibrations } from '@digi/workbench-core/profile/calibration-active.ts';

export function createCalibrationHub(active: ActiveCalibrations) {
  const [calibrating, setCalibrating] = createSignal(false);
  return { calibrating, setCalibrating, active };
}

export type CalibrationHub = ReturnType<typeof createCalibrationHub>;
