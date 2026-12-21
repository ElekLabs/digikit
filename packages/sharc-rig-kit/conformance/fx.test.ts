/**
 * Every effect module must pass this suite, whatever it does (docs/TESTING.md "FX conformance").
 *
 * The cases come from src/cases.ts `fxCases`: test signals (silence, DC, square, noise, impulse, sine, ramp), the parameter words at their limits, per-block
 * modulation, an effect that is switched on and off, and a long run. Each runs the effect behind core/fx on the generated native core (src/fx.ts) and checks,
 * for every block, that the hook returns, the context and the stock function's registers come back, the adapter did not have to refuse the block, the module
 * wrote only memory it owns, the master stays bounded and the instruction count is within the budget (src/checks.ts).
 *
 * One run per module with `DIGI_JOBS` at a time. Select with DIGI_CONFORM_MODULES=test/dyn-fx-gain,... (`mise run module:check NAME` sets it). Reports go to
 * `DIGI_CONFORM_REPORTS`, else dist/conformance-rig/ of the worktree (never committed).
 */
import { beforeAll, describe, expect, it } from 'vitest';
import {
  FX_ADAPTER_MAX,
  FX_NEGATIVE,
  conformFx,
  fxGroups,
  fxLabel,
  fxSpecs,
  groupsWithoutResult,
  jobsFromEnv,
  runPool,
  writeReport,
  type FxReport,
} from '../src/index.ts';

const MAX_SHOWN = 6;

const wanted = new Set((process.env.DIGI_CONFORM_MODULES ?? '').split(',').filter(Boolean));
const specs = fxSpecs().filter((s) => !wanted.size || wanted.has(s.module));
const negatives = fxSpecs(true).filter((s) => !wanted.size || wanted.has(s.module));
const reports = new Map<string, FxReport>();

// The pool run is the whole-run limit: hookTimeout of vitest.host/sharc-rig-conformance.json (a hang guard, about 10x the 80 s run).
beforeAll(async () => {
  const done = await runPool(specs, jobsFromEnv(), (s) => conformFx(s));
  specs.forEach((s, i) => {
    reports.set(fxLabel(s), done[i]!);
    writeReport(done[i]!);
  });
});

if (specs.length > 0) {
  // the groups are the ones the generated cases name (src/conform.ts fxGroups), so none can go unasserted
  describe.each(fxGroups())('effect conformance, group %s', (group) => {
    it.each(specs.map(fxLabel))('%s', (label) => {
      const cases = reports.get(label)!.cases.filter((c) => c.group === group);
      expect(groupsWithoutResult([group], cases), `${label}: generated group has no result`).toEqual([]);
      const bad = cases.filter((c) => c.failure);
      if (bad.length) {
        const shown = bad
          .slice(0, MAX_SHOWN)
          .map((c) => `  ${c.failure}`)
          .join('\n');
        const more = bad.length > MAX_SHOWN ? `\n  ... and ${bad.length - MAX_SHOWN} more` : '';
        expect.fail(`${label} group ${group}: ${bad.length} of ${cases.length} cases failed\n${shown}${more}`);
      }
    });
  });

  describe('the worst block', () => {
    it.each(specs.map(fxLabel))('%s stays within the budget', (label) => {
      const r = reports.get(label)!;
      const steady = Math.max(...r.cases.map((c) => c.steady));
      console.log(
        `${label}: worst block ${steady} instructions (budget ${r.budget.effect} for the effect + ${FX_ADAPTER_MAX} for core/fx)`,
      );
      expect(steady).toBeLessThanOrEqual(r.budget.effect + r.budget.adapter);
    });
  });
}

it('finds effect modules', () => {
  const found = specs.length + negatives.length;
  const manualSelection = !process.env.DIGI_CONFORM_ROOT && wanted.size > 0;
  expect(found > 0 || manualSelection, 'no effect module found').toBe(true);
});

if (negatives.length > 0)
  describe('the suite rejects an effect that writes a NaN', () => {
    it.each(negatives.map((s) => [fxLabel(s), s] as const))('%s', async (_label, spec) => {
      const rep = await conformFx(spec, { groups: ['signals'] });
      const failures = rep.cases.flatMap((c) => (c.failure ? [c.failure] : []));
      expect(failures.length).toBeGreaterThan(0);
      for (const f of failures) expect(f).toContain(FX_NEGATIVE[spec.module]);
    });
  });
