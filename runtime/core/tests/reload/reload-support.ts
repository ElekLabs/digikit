import { word } from '@digi/test-support';
import { expect } from 'vitest';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { planSymbol, type RuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { needPool } from '@digi/dk-session';

// What every reload test checks after a job (shared by reload.device.test.ts, the sound of a swap, and reload-bookkeeping.device.test.ts, its bookkeeping).

/** Byte offsets in DkrtBootInfo (runtime/core/abi.toml) and in the `machine_view` entry of core/ui (word 0: the view variable, word 1: the builder). */
const VIEW_INFO_VAR = 0;
const VIEW_INFO_BUILD = 4;
export const popcount = (n: number) => n.toString(2).replaceAll('0', '').length;

export const moduleRows = async (rt: TestRuntime) => (await rt.dk.modules()).filter((m) => m.name !== DEBUG_MODULE);

export const epochOf = async (rt: TestRuntime): Promise<number> => {
  const e = (await rt.session.status()).epoch;
  if (typeof e !== 'number') throw new Error('daemon status must report a numeric epoch');
  return e;
};

/** What every reload leaves: see the header. */
export async function expectReloadLeftNothing(rt: TestRuntime, plan: RuntimePlan, why: string, epoch: number): Promise<void> {
  expect(await epochOf(rt), `${why}: a boot happened`).toBe(epoch);
  const [cap, mods] = [await rt.dk.capacity(), await moduleRows(rt)];
  const named = mods.reduce((n, m) => n + popcount(m.rows), 0);
  expect(needPool(cap, 'machines.voice_rows').used, `${why}: voice rows in use (the row masks of the modules name ${named}; a placeholder row would be one more)`).toBe(named);
  // the runtime's table checks ran over the real firmware tables (host tests run them over fakes only)
  expect((await rt.dk.readLog()).filter((e) => e.kind === LOG_KIND.TABLE_BAD), `${why}: a table check failed`).toEqual([]);
  const info = planSymbol(plan, 'ui_machine_view_info');
  const viewVar = await word(rt.session, info + VIEW_INFO_VAR);
  expect(viewVar, `${why}: the machine_view entry of core/ui names the variable that holds the machine selection view`).not.toBe(0);
  expect(await word(rt.session, info + VIEW_INFO_BUILD), `${why}: the machine_view entry names the list builder`).not.toBe(0);
  expect(await word(rt.session, viewVar), `${why}: the hook remembered the machine selection view`).not.toBe(0);
}

/** One reload of `modulePath`, then the checks of `expectReloadLeftNothing`. */
export async function reloadChecked(rt: TestRuntime, plan: RuntimePlan, modulePath: string, why: string, epoch: number): Promise<void> {
  const end = await rt.dk.reloadAndWait(modulePath);
  expect(end, `${why}: the reload of ${modulePath}`).toEqual({ result: 0, unloaded: true });
  await expectReloadLeftNothing(rt, plan, why, epoch);
}
