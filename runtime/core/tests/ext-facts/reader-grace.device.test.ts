import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { expect } from 'vitest';
import { sendCc, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { be32, concat } from '@digi/dk-session/bytes';
import { DATA } from '@digi/dk-session/rpcdata';
import { deviceIds, repoRoot, word } from '@digi/test-support';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "how many UI passes the firmware's scheduler keeps a preempted below-UI task off the CPU (the O2 grace of docs/plans/extensibility.md)",
  devices: 'all',
  sources: ['runtime/platform/rows/module.toml', 'runtime/core/tests/ext-facts/tasks-*.json'],
});

/**
 * O2 (docs/plans/extensibility.md section 14): the grace in UI passes for a platform table that a task below the UI task reads.
 *
 * A service stop rewrites its rows to vacant values; a below-UI task that was in the middle of a read may still hold the old row pointer, and keeps it while the UI task keeps it off the CPU.
 * The grace is what the table waits, in UI passes, before the service's memory is freed. The fact the firmware shows is how many UI passes a preempted reader task can stay preempted:
 * a task that is not parked (its wait object does not hold its own TCB, the park rule of the installer) when the scheduler switches away from it is preempted or sleeping, and the span
 * runs to the switch that gives it the CPU again. The count is the UI loop's passes in between (the UI-loop site, one hit per pass).
 *
 * The observation that refutes the grace: any span of a task that reads rows longer than the grace, while the task is under load (host requests, panel keys). The test asserts none,
 * and writes the measured longest span per task to the run directory.
 */
const SWITCH_OUT = 0x40000410; // the task-switch trap handler of the kernel: the current task is the outgoing one (finding: kernel is the same on every image)
const SWITCH_IN = 0x40000452; // its instruction after the new task became the current one
const QUEUE_WAITER = 0xc; // the waiter word of a queue (its semaphore is at +8)
const SEM_WAITER = 0x4;
const OBJECT_WAITER = 0x18; // BgWorker-shaped tasks: the job loop pends on the semaphore at object + 0x14
const QUEUE_BUFFER = 0x14;

interface TaskRow {
  name: string;
  tcb: number;
  /** Address of the waiter word, resolved after the boot. */
  waiter: number;
}

const cstr = (path: string) => concat(new TextEncoder().encode(path), Uint8Array.of(0));
/** The stock Data API's List of a route (the Ob RPC worker's callback): the reply must start with the OK status byte. */
async function listRoute(dk: { rpc(type: number, payload: Uint8Array): Promise<Uint8Array> }, route: string): Promise<void> {
  const r = await dk.rpc(DATA.LIST, concat(cstr(route), be32(0), be32(0), Uint8Array.of(0)));
  expect(r[0], `the stock Data API lists ${route}`).toBe(1);
}

const num = (s: string) => Number(s);
const HERE = path.dirname(new URL(import.meta.url).pathname);

/** The grace flashed for the tables with a task reader: one value, from the rows module declaration. */
function declaredGrace(): number {
  const toml = parse(fs.readFileSync(path.join(repoRoot(), 'runtime/platform/rows/module.toml'), 'utf8')) as {
    table?: { name: string; readers: string[]; grace?: number }[];
  };
  const graces = new Set((toml.table ?? []).filter((t) => t.readers.includes('task')).map((t) => t.grace));
  expect([...graces], 'the tables with a task reader declare one grace').toHaveLength(1);
  return [...graces][0]!;
}

runtimeTests(
  'a below-UI task that a UI pass preempts gets the CPU again within the grace of the tables it reads',
  async (rt) => {
    const { session, dk, ui } = rt;
    await expectRuntimeReady(session);
    const device = session.options.device;
    const firmware = session.options.firmware;
    const anchor = (name: string) => portAnchorAddress(device, firmware, name);
    const grace = declaredGrace();

    // the tasks: the Ob workers and the async MIDI worker from the data file, the BgWorker and the console task from the port file
    const file = JSON.parse(fs.readFileSync(path.join(HERE, `tasks-${device}.json`), 'utf8')) as {
      tasks: { name: string; tcb: string; wait: { kind: 'queue' | 'sem' | 'cell'; addr: string } }[];
    };
    const tasks: TaskRow[] = [];
    for (const t of file.tasks) {
      const addr = num(t.wait.addr);
      if (t.wait.kind === 'queue') tasks.push({ name: t.name, tcb: num(t.tcb), waiter: addr + QUEUE_WAITER });
      else if (t.wait.kind === 'sem') tasks.push({ name: t.name, tcb: num(t.tcb), waiter: addr + SEM_WAITER });
      else tasks.push({ name: t.name, tcb: num(t.tcb), waiter: (await word(session, addr)) + OBJECT_WAITER });
    }
    const bgObject = await word(session, anchor('cf.rtos.value.bgworker.cell'));
    expect(bgObject, 'the BgWorker object exists after the boot').not.toBe(0);
    tasks.push({ name: 'BgWorker', tcb: anchor('cf.rtos.value.bgworker.tcb'), waiter: bgObject + OBJECT_WAITER });
    const queue = anchor('cf.rtos.value.console.queue');
    if ((await word(session, queue + QUEUE_BUFFER)) !== 0) tasks.push({ name: 'Console', tcb: anchor('cf.rtos.value.console.tcb'), waiter: queue + QUEUE_WAITER });

    await armTrace(session, {
      taskPtr: anchor('cf.rtos.value.current_tcb'),
      keep: 60_000,
      probes: [
        { pc: SWITCH_OUT, label: 'out', words: tasks.map((t) => t.waiter) },
        { pc: SWITCH_IN, label: 'in' },
        { pc: anchor('cf.view.site.ui_loop'), label: 'ui' },
      ],
    });

    // load: the stock Data API (the Ob RPC worker's callbacks: list the projects and the sound banks) MIDI input and panel keys
    for (let round = 0; round < 5; round++) {
      await listRoute(dk, '/projects');
      await listRoute(dk, '/soundbanks');
      for (let i = 0; i < 2; i++) await ui.tap('TRIG 1', { until: { drained: true } });
    }
    // USB MIDI input (the input task and the async MIDI worker): control changes and a note
    for (let v = 0; v < 60; v++) await sendCc(rt, 1, 74, v);
    await sendNote(rt, 1, 60, 100);
    await sendNoteOff(rt, 1, 60);
    // the BgWorker's jobs: a project save and a load of it
    await savePanelProject(rt);
    await loadPanelProject(rt);
    // the facts below are the counts of the trace: wait (in emulated time) until the probes have seen them
    await pollEmulated(session, () => readTrace(session), (t) => t.counts.ui! > 50 && t.counts.out! > 50, {
      emulatedMs: 30_000,
      message: 'the UI loop and the scheduler switches are not both in the trace',
      retry: true,
    });
    const { hits, counts } = await readTrace(session);
    expect(counts.ui, 'the UI loop site is hit').toBeGreaterThan(50);
    expect(counts.out, 'the scheduler switched tasks').toBeGreaterThan(50);

    // spans: a task not parked at its switch-out is preempted (or sleeps) until the switch that makes it current; count the UI passes meanwhile
    const longest = new Map<number, number>();
    const spans = new Map<number, Record<number, number>>();
    const parkedSwitches = new Map<number, number>();
    const preempted = new Map<number, number>();
    let passes = 0;
    for (const h of hits) {
      if (h.label === 'ui') passes++;
      else if (h.label === 'out') {
        const i = tasks.findIndex((t) => t.tcb === h.task);
        if (i < 0) continue;
        if (h.words[i] === tasks[i]!.tcb) parkedSwitches.set(i, (parkedSwitches.get(i) ?? 0) + 1);
        else preempted.set(i, passes);
      } else {
        const i = tasks.findIndex((t) => t.tcb === h.task);
        const since = i < 0 ? undefined : preempted.get(i);
        if (since === undefined) continue;
        longest.set(i, Math.max(longest.get(i) ?? 0, passes - since));
        const hist = spans.get(i) ?? {};
        hist[passes - since] = (hist[passes - since] ?? 0) + 1;
        spans.set(i, hist);
        preempted.delete(i);
      }
    }
    const switchedOut: Record<string, number> = {};
    for (const h of hits) if (h.label === 'out') switchedOut[(h.task ?? 0).toString(16)] = (switchedOut[(h.task ?? 0).toString(16)] ?? 0) + 1;
    const report = tasks.map((t, i) => ({
      task: t.name,
      parkedSwitches: parkedSwitches.get(i) ?? 0,
      longestPreemptionPasses: longest.get(i) ?? 0,
      spansByPasses: spans.get(i) ?? {},
    }));
    fs.writeFileSync(path.join(session.runDir, 'reader-grace.json'), JSON.stringify({ device, grace, passes, counts, switchedOut, report }, null, 2));
    console.log(`O2 ${device}: grace ${grace}, ${passes} UI passes, switched out ${JSON.stringify(switchedOut)} ${JSON.stringify(report)}`);

    // a task is classified when the scheduler switched it out while it waited at its wait object at least once (the park rule reads the right words); a task that never does
    // is reported and left out (it was not exercised, or it sleeps: its spans would count the sleep). The BgWorker, the one task of the port facts that a panel flow runs, must be classified.
    const required = (t: TaskRow) => t.name === 'BgWorker';
    expect(
      tasks.flatMap((t, i) => (required(t) && (parkedSwitches.get(i) ?? 0) === 0 ? [t.name] : [])),
      'the BgWorker blocked at its wait object at least once (the park rule reads the right words)',
    ).toEqual([]);
    expect(
      report.filter((r) => r.parkedSwitches > 0 && r.longestPreemptionPasses > grace),
      `a task stayed preempted for more UI passes than the grace of ${grace}`,
    ).toEqual([]);
    await session.expectNoFault('reader grace');
  },
  { dsp: 'zero', devices: deviceIds() },
);
