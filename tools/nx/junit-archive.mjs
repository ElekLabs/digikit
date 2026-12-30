// Per-test timings of a gate run: nextest writes one junit.xml per target dir, and the next run overwrites it. When the gate
// gives the run a trace dir (DIGI_TRACE_DIR, out/runs/gate/<stamp>/), a nextest task copies its report to <trace dir>/junit/<label>.xml
// after it ran (tasks that finish together share one store, so a file can hold a neighbour's suites: the suite names say which crate); Vitest writes its reports there too (vitest.host.config.ts, tests/regression/vitest.config.ts). No trace dir, no copy.
//
//   node tools/nx/junit-archive.mjs LABEL STORE_ROOT -- CMD...     run CMD, then archive STORE_ROOT/nextest/default/junit.xml
// STORE_ROOT is `target` of the crate's workspace: nextest keeps its store there whatever --target-dir or CARGO_TARGET_DIR say.
//   import { archiveNextestJunit, junitFileFor } from './junit-archive.mjs'
import { spawn } from 'node:child_process';
import { constants as osConstants } from 'node:os';
import { copyFileSync, mkdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

/** The report file of `label` in the run's trace dir, or undefined outside a gate run. A label with a path separator is flattened. */
export const junitFileFor = (label, env = process.env) =>
  env.DIGI_TRACE_DIR ? join(env.DIGI_TRACE_DIR, 'junit', `${label.replace(/[^\w.-]+/g, '_')}.xml`) : undefined;

/** Copy the nextest report of a run that began at `since` (ms) into the trace dir; true when copied. */
export const archiveNextestJunit = (label, storeRoot, since, env = process.env) => {
  const to = junitFileFor(label, env);
  const from = join(storeRoot, 'nextest', 'default', 'junit.xml');
  try {
    if (!to || statSync(from).mtimeMs < since) return false;
    mkdirSync(join(env.DIGI_TRACE_DIR, 'junit'), { recursive: true });
    copyFileSync(from, to);
    return true;
  } catch {
    return false; // the timings are optional: a missing report never fails a test task
  }
};

const main = (argv) => {
  const sep = argv.indexOf('--');
  if (sep !== 2) {
    console.error('usage: node tools/nx/junit-archive.mjs LABEL STORE_ROOT -- CMD...');
    process.exit(2);
  }
  const [label, storeRoot] = argv;
  const [bin, ...args] = argv.slice(sep + 1);
  const since = Date.now() - 1000;
  const child = spawn(bin, args, { stdio: 'inherit' });
  for (const signal of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(signal, () => child.kill(signal));
  child.on('error', (error) => {
    console.error(`junit-archive: ${error.message}`);
    process.exit(1);
  });
  child.on('close', (code, signal) => {
    archiveNextestJunit(label, storeRoot, since);
    process.exit(code ?? (signal ? 128 + (osConstants.signals[signal] ?? 0) : 1));
  });
};

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) main(process.argv.slice(2));
