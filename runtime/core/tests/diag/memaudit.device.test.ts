import { defineMemaudit, type AuditSet } from '@digi/regression/runtime/memaudit-suite.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  dsp: 'link',
  modules: [
    'test/c-demo',
    'test/dyn-demo',
    'test/dyn-demo-stray',
    'test/dyn-dn2',
    'test/sine',
    'core/services/machines',
  ],
  incidental: [
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host the fixtures need; the machines service is not exercised here',
    },
  ],
  plusdrive: true,
});

/**
 * The ColdFire memory audit (ported from the Python scenarios memaudit-{dt2,dn2}, -stray and -full; mapping in docs/plans/ledgers/debug-card-safe.md).
 * test/dyn-demo's tick function runs on every UI pass; test/c-demo is loaded and not called.
 */

/** The clean sets: the guard must report no store; a run-time machine of the set is on track 1. */
defineMemaudit((device): AuditSet =>
  device === 'dt2'
    ? {
        title: 'clean set',
        modules: ['test/c-demo', 'test/dyn-demo', 'test/sine'],
        mustRun: ['test/dyn-demo'],
        machines: [{ track: 1, module: 'test/sine', machine: 'sine', hint: 7 }],
      }
    : {
        title: 'clean set',
        modules: ['test/c-demo', 'test/dyn-demo', 'test/dyn-dn2'],
        mustRun: ['test/dyn-demo'],
        machines: [{ track: 1, module: 'test/dyn-dn2', machine: 'dyn_pluck', hint: 5 }],
      },
);

/** Negative control: test/dyn-demo-stray stores one word 128 KiB above its counter, in the arena and outside its block, on its 500th tick. */
defineMemaudit(() => ({
  title: 'stray store',
  modules: ['test/c-demo', 'test/dyn-demo-stray'],
  mustRun: ['test/dyn-demo-stray'],
  stray: 'test/dyn-demo-stray',
}));

/** Every limit used (docs/plans/capacity-isolation.md): behind test/dyn-demo the full set of the capacity tests and three modules that do not fit. Full tier. */
defineMemaudit(
  () => ({
    title: 'full set',
    modules: ['test/dyn-demo'],
    mustRun: ['test/dyn-demo'],
    full: true,
  }),
  { full: true },
);
