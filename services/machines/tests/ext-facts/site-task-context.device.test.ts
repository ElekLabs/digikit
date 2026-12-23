import { expect } from 'vitest';
import { deviceIds, type Device } from '@digi/test-support';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress, portDeclaration } from '@digi/regression/runtime/device-data.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'which firmware task executes the two task-context machine hook sites of the peer-CPU device (the O7 fact of docs/plans/extensibility.md)',
  devices: { where: 'capabilities.dsp', is: 'peer' },
  dsp: 'zero',
});

/**
 * O7 (docs/plans/extensibility.md section 14): which task runs the two hooks that ports/fw/machine.toml declares `context = "task"` for the device whose port file has them
 * (`cf.machine.hook.gain_index`, `cf.machine.hook.track_type_store`)? The installer writes a `task` hook only while the BgWorker and the console task are parked (loader/park.rs), which
 * is right only if no other task runs the site. The PC probe at each site counts the hits per task and interrupt level; the TCBs of the two parked tasks are the port facts
 * (`cf.rtos.value.bgworker.tcb`, `cf.rtos.value.console.tcb`), the UI task is the one that hits the UI-loop site. Observed: the type store runs in the BgWorker at task level;
 * the gain site is hit only at interrupt level 5 (in whichever task is interrupted), so its `context = "task"` declaration is wrong for this device.
 */
const SITES = ['cf.machine.site.gain_index', 'cf.machine.site.track_type_store'];
const has = (d: Device) => SITES.every((s) => (portDeclaration(d, FIRMWARE[d]).anchor ?? []).some((a) => a.name === s));

runtimeTests(
  'the type store hook runs in the BgWorker and the gain hook in an interrupt',
  async (rt) => {
    const { session, ui } = rt;
    await expectRuntimeReady(session);
    const device = session.options.device;
    const anchor = (name: string) => portAnchorAddress(device, session.options.firmware, name);
    await armTrace(session, {
      taskPtr: anchor('cf.rtos.value.current_tcb'),
      keep: 4000,
      probes: [...SITES.map((s) => ({ pc: anchor(s), label: s })), { pc: anchor('cf.view.site.ui_loop'), label: 'ui' }],
    });
    // the machine type of a track is stored when a sound is applied to it (kit, project and track changes) and the gain is read when a voice starts: select the tracks and trig them
    for (let track = 1; track <= 8; track++) {
      await ui.tap(`TRIG ${track}`, { until: { drained: true } });
      await ui.tap(`TRIG ${track}`, { until: { drained: true } });
    }
    // a project save and its load apply the sound of every track (the machine type of a track is stored)
    await savePanelProject(rt);
    await loadPanelProject(rt);
    // the sites the facts below are about: wait (in emulated time) until the probes have seen them
    await pollEmulated(session, () => readTrace(session, { allowTruncated: true }), (t) => SITES.every((s) => t.counts[s]! > 0), {
      emulatedMs: 30_000,
      message: 'a probed site was not hit by the project save and load',
    });
    const { counts, byTask } = await readTrace(session, { allowTruncated: true });
    const names = new Map<number, string>([
      [anchor('cf.rtos.value.bgworker.tcb'), 'BgWorker'],
      [anchor('cf.rtos.value.console.tcb'), 'Console'],
    ]);
    // the UI task is the one that runs the UI-loop site
    const uiTask = byTask.ui!.reduce((a, b) => (b.count > a.count ? b : a)).task;
    if (uiTask !== null) names.set(uiTask, 'UI');
    const bySite = Object.fromEntries(
      SITES.map((s) => [
        s,
        byTask[s]!.reduce<Record<string, number>>((m, e) => {
          const n = e.task === null ? 'unknown' : (names.get(e.task) ?? `other ${e.task.toString(16)}`);
          m[`${n} ipl${e.ipl}`] = (m[`${n} ipl${e.ipl}`] ?? 0) + e.count;
          return m;
        }, {}),
      ]),
    );
    console.log(`O7 ${device}: ${JSON.stringify(counts)} ${JSON.stringify(bySite)}`);
    expect(counts.ui, 'the UI loop site is hit (the probe works)').toBeGreaterThan(0);
    const [gain, store] = SITES as [string, string];
    expect(counts[gain], `${gain} was exercised`).toBeGreaterThan(0);
    expect(counts[store], `${store} was exercised`).toBeGreaterThan(0);
    // the type store is the BgWorker's, at task level (the project load that applies the sounds)
    expect(Object.keys(bySite[store]!), `${store} runs in the BgWorker only`).toEqual(['BgWorker ipl0']);
    // the gain is not a task hook: every hit is at interrupt level (the interrupted task is whichever runs), so neither parked task is its context
    expect(
      byTask[gain]!.filter((e) => e.ipl === 0),
      `${gain} has no hit at task level`,
    ).toEqual([]);
    await session.expectNoFault('task hook context');
  },
  { devices: deviceIds().filter(has) },
);
