// The header of the report: cores, load, busy share and the emulator core budget.

const busyOf = (before, after, from, to) => {
  let idle = 0;
  let total = 0;
  for (let i = from; i < Math.min(to, after.length); i++) {
    const sum = (c) => Object.values(c.times).reduce((a, b) => a + b, 0);
    total += sum(after[i]) - sum(before[i]);
    idle += after[i].times.idle - before[i].times.idle;
  }
  return total > 0 ? Math.round(100 * (1 - idle / total)) : 0;
};

// Busy percent from two `os.cpus()` samples. On Apple Silicon the performance cores come first in that order
// (measured under load), so the P/E split follows `coreCounts`; elsewhere only the overall figure is given.
export const busyShare = (before, after, { performance, efficiency }) => ({
  overall: busyOf(before, after, 0, after.length),
  ...(efficiency > 0
    ? { p: busyOf(before, after, 0, performance), e: busyOf(before, after, performance, after.length) }
    : {}),
});

// `emulators`: the slot holders (their cores). `capacity`: the emulator core budget, the one admission rule (tools/devtools/emu-slot.mjs).
export const machineSnapshot = ({ cores, load, busy, emulators, capacity }) => ({
  cores,
  load,
  busy,
  emulatorCores: { used: emulators.reduce((sum, e) => sum + e.cores, 0), budget: capacity },
});
