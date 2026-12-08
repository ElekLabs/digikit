import { JobBusyError, type JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import { expect, test, vi } from 'vitest';
import type { Command } from '../src/session/command';
import { createExecutor, Reported, type RunHooks, type StepContext, type StepResult } from '../src/session/executor';
import { makePlan, type Answers, type Inquiry, type Outcome, type Step } from '../src/session/plan';

const command: Command = { kind: 'close' };
const step = (kind: string, extra: object = {}) => ({ kind, ...extra }) as unknown as Step;
const kinds = (steps: Step[]) => steps.map((s) => s.kind);

function setup(options: {
  plan: (answers: Answers) => Outcome;
  perform?: (step: Step, context: StepContext) => Promise<StepResult>;
  ask?: (inquiry: Inquiry) => Promise<Partial<Answers>>;
  runJob?: (work: (job: JobHandle) => Promise<unknown>) => Promise<unknown>;
}) {
  /** The jobs the executor opened: the scope and the label of each, in order. */
  const opened: { scope: string; label: string; cancel: boolean }[] = [];
  const events: string[] = [];
  const job = { progress: vi.fn(), note: vi.fn() } as unknown as JobHandle;
  const performed: Step[] = [];
  const logFailure = vi.fn<(text: string, error: unknown) => void>();
  const ctrl = new AbortController();
  const hooks: RunHooks = { signal: ctrl.signal, abort: () => ctrl.abort(), progress: vi.fn() };
  const executor = createExecutor({
    plan: (_command, answers) => {
      events.push('plan');
      return options.plan(answers);
    },
    ask: async (inquiry) => {
      events.push(`ask ${(inquiry as { ask: string }).ask}`);
      return options.ask ? options.ask(inquiry) : {};
    },
    perform: async (s, context) => {
      events.push(`perform ${s.kind}`);
      performed.push(s);
      return options.perform?.(s, context);
    },
    jobs: {
      run: (async (
        scope: string,
        label: string,
        work: (job: JobHandle) => Promise<unknown>,
        jobOptions?: { cancel?: () => void },
      ) => {
        opened.push({ scope, label, cancel: !!jobOptions?.cancel });
        return options.runJob ? options.runJob(work) : work(job);
      }) as never,
    },
    logFailure,
  });
  return { executor, hooks, ctrl, events, job, performed, logFailure, opened };
}

test('every inquiry is answered before the plan, and nothing is performed before the plan is whole', async () => {
  const { executor, hooks, events } = setup({
    plan: (answers) => {
      if (answers.leave === undefined) return { kind: 'inquiry', ask: 'leave', message: '', save: '', discard: '' };
      if (answers.cardChange === undefined) return { kind: 'inquiry', ask: 'cardChange' };
      return makePlan('Closing', [step('persist'), step('stop')]);
    },
    ask: async (inquiry) =>
      inquiry.kind === 'inquiry' && (inquiry as { ask: string }).ask === 'leave'
        ? { leave: 'save' }
        : { cardChange: null },
  });
  expect(await executor.execute(command, hooks)).toEqual({ kind: 'done' });
  expect(events).toEqual([
    'plan',
    'ask leave',
    'plan',
    'ask cardChange',
    'plan',
    'perform clearNotice',
    'perform persist',
    'perform stop',
  ]);
});

test('a refusal after the last answer performs nothing, and a failed question ends the command with a Log line', async () => {
  const refused = setup({
    plan: (answers) =>
      answers.leave
        ? { kind: 'refused', why: 'cancelled' }
        : { kind: 'inquiry', ask: 'leave', message: '', save: '', discard: '' },
    ask: async () => ({ leave: 'cancel' }),
  });
  expect(await refused.executor.execute(command, refused.hooks)).toEqual({ kind: 'refused', why: 'cancelled' });
  expect(refused.performed).toEqual([]);

  const failed = setup({
    plan: () => ({ kind: 'inquiry', ask: 'cardChange' }),
    ask: async () => {
      throw new Error('digest failed');
    },
  });
  expect(await failed.executor.execute(command, failed.hooks)).toMatchObject({ kind: 'failed' });
  expect(failed.logFailure).toHaveBeenCalledExactlyOnceWith('close failed', expect.any(Error));
  expect(failed.performed).toEqual([]);
});

test('a native pick is not withdrawable while it is open, a question of the app is, and the run asks again after the answer', async () => {
  const progress = vi.fn();
  const { executor, ctrl } = setup({
    plan: (answers) => {
      if (answers.path === undefined) return { kind: 'inquiry', ask: 'path' };
      if (answers.leave === undefined) return { kind: 'inquiry', ask: 'leave', message: '', save: '', discard: '' };
      return makePlan('Opening', [step('setDocument')]);
    },
    ask: async (inquiry) =>
      inquiry.kind === 'inquiry' && inquiry.ask === 'path' ? { path: '/a' } : { leave: 'discard' },
  });
  expect(await executor.execute(command, { signal: ctrl.signal, abort: () => ctrl.abort(), progress })).toEqual({
    kind: 'done',
  });
  expect(
    progress.mock.calls
      .map(([patch]) => (patch as { asking?: boolean }).asking)
      .filter((asking) => asking !== undefined),
  ).toEqual([
    false, // the native pick is open
    true, // answered: nothing has changed yet
    true, // the question of the app is open
    true,
    false, // the plan is whole
  ]);
});

test('an abort during a question ends the run and nothing has changed', async () => {
  const made = setup({
    plan: (answers) => (answers.path ? makePlan('Opening', [step('setDocument')]) : { kind: 'inquiry', ask: 'path' }),
    ask: async () => {
      made.ctrl.abort();
      return { path: '/ws' };
    },
  });
  expect(await made.executor.execute(command, made.hooks)).toEqual({ kind: 'cancelled' });
  expect(made.performed).toEqual([]);
});

test('an abort before the commit step ends the run: the steps after it, and the cleanup, do not run', async () => {
  const made = setup({
    plan: () =>
      makePlan('Opening', [step('mount'), step('stop'), step('setDocument'), step('boot'), step('discardWorking')], {
        commit: 'setDocument',
      }),
    perform: async (s) => {
      if (s.kind === 'mount') made.ctrl.abort(); // the Cancel arrives while the card is built
    },
  });
  expect(await made.executor.execute(command, made.hooks)).toEqual({ kind: 'cancelled' });
  expect(kinds(made.performed)).toEqual(['clearNotice', 'mount']);
});

test('the commit is never interrupted, and after it only a boot stops, with the result cancelled', async () => {
  const progress: unknown[] = [];
  const made = setup({
    plan: () =>
      makePlan('Opening', [step('setDocument'), step('mount'), step('boot'), step('note')], { commit: 'setDocument' }),
    perform: async (s) => {
      if (s.kind === 'setDocument') made.ctrl.abort(); // the abort arrives during the commit step
      if (s.kind === 'boot') return { kind: 'cancelled' };
    },
  });
  made.hooks.progress = (patch) => void progress.push(patch);
  expect(await made.executor.execute(command, made.hooks)).toEqual({ kind: 'cancelled' });
  // the commit step ran to its end, and so did the steps after it up to the boot; the boot is what stops
  expect(kinds(made.performed)).toEqual(['clearNotice', 'setDocument', 'mount', 'boot']);
  expect(progress).toEqual(expect.arrayContaining([{ booting: true }, { booting: false }]));
});

test('a failure after the commit ends the run, logs the plan label once, skips the later steps and still cleans up', async () => {
  const made = setup({
    plan: () =>
      makePlan(
        'Opening Fw',
        [step('setDocument'), step('mount'), step('boot'), step('note'), step('discardWorking', { id: 'x' })],
        { commit: 'setDocument' },
      ),
    perform: async (s) => {
      if (s.kind === 'boot') throw new Error('boot failed');
    },
  });
  expect(await made.executor.execute(command, made.hooks)).toMatchObject({ kind: 'failed' });
  expect(made.logFailure).toHaveBeenCalledExactlyOnceWith('Opening Fw failed', expect.any(Error));
  expect(kinds(made.performed)).toEqual(['clearNotice', 'setDocument', 'mount', 'boot', 'discardWorking']);
});

test('the cleanup runs when the boot after the commit was interrupted', async () => {
  const interrupted = setup({
    plan: () =>
      makePlan('Opening', [step('setDocument'), step('boot'), step('discardWorking', { id: 'x' })], {
        commit: 'setDocument',
      }),
    perform: async (s) => (s.kind === 'boot' ? { kind: 'cancelled' } : undefined),
  });
  expect(await interrupted.executor.execute(command, interrupted.hooks)).toEqual({ kind: 'cancelled' });
  expect(kinds(interrupted.performed)).toEqual(['clearNotice', 'setDocument', 'boot', 'discardWorking']);
});

test.each(['persist', 'stop', 'openSlot'])(
  'a failure in %s, a step before the commit, runs no cleanup: what the plan would delete is still wanted',
  async (failing) => {
    const made = setup({
      plan: () =>
        makePlan(
          'Closing',
          [step('persist'), step('stop'), step('openSlot'), step('setDocument'), step('discardWorking', { id: 'x' })],
          { commit: 'setDocument' },
        ),
      perform: async (s) => {
        if (s.kind === failing) throw new Reported('It failed.');
      },
    });
    expect(await made.executor.execute(command, made.hooks)).toMatchObject({ kind: 'failed' });
    expect(kinds(made.performed)).not.toContain('setDocument');
    expect(kinds(made.performed), 'the old workspace keeps its working folder').not.toContain('discardWorking');
  },
);

test('a step that reported its own failure adds no second line', async () => {
  const made = setup({
    plan: () => makePlan('Saving', [step('persist')]),
    perform: async () => {
      throw new Reported('The write failed.');
    },
  });
  expect(await made.executor.execute(command, made.hooks)).toMatchObject({ kind: 'failed' });
  expect(made.logFailure).not.toHaveBeenCalled();
});

test('a cleanup step runs after the others, and a failure of it is a Log line that does not fail the command', async () => {
  const made = setup({
    plan: () =>
      makePlan('Closing', [step('setDocument'), step('discardWorking', { id: 'x' }), step('note')], {
        commit: 'setDocument',
      }),
    perform: async (s) => {
      if (s.kind === 'discardWorking') throw new Error('folder busy');
    },
  });
  expect(await made.executor.execute(command, made.hooks)).toEqual({ kind: 'done' });
  expect(kinds(made.performed)).toEqual(['clearNotice', 'setDocument', 'note', 'discardWorking']);
  expect(made.logFailure).toHaveBeenCalledExactlyOnceWith('Closing: cleaning up failed', expect.any(Error));
});

test('a plan with no commit runs every step in order, a deletion included: it has nothing to clean up after', async () => {
  const made = setup({
    plan: () => makePlan('Discarding', [step('discardWorking', { id: 'x' }), step('note')], { job: false }),
  });
  expect(await made.executor.execute(command, made.hooks)).toEqual({ kind: 'done' });
  expect(kinds(made.performed)).toEqual(['discardWorking', 'note']);
});

test('a result a step stages is the one a later step takes, and each run has its own', async () => {
  const taken: unknown[] = [];
  const plan = () =>
    makePlan('New', [step('create', { spec: { kind: 'folder' } }), step('setDocument', { take: 'create' })]);
  const made = setup({
    plan,
    perform: async (s, { staged }) => {
      if (s.kind === 'create') staged.put('create', { root: '/made' } as never);
      else if (s.kind === 'setDocument') taken.push(staged.take('create'));
    },
  });
  await made.executor.execute(command, made.hooks);
  expect(taken).toEqual([{ root: '/made' }]);
  // a second run starts with nothing staged
  const second = setup({
    plan: () => makePlan('New', [step('setDocument', { take: 'create' })]),
    perform: async (s, { staged }) => (s.kind === 'setDocument' ? void staged.take('create') : undefined),
  });
  expect(await second.executor.execute(command, second.hooks)).toMatchObject({ kind: 'failed' });
});

test('the steps run in jobs by scope: the workspace job to the boot, the boot in a job of the emulator that offers a Cancel, and a step with a text shows it first', async () => {
  const contexts: Record<string, JobHandle | undefined> = {};
  const made = setup({
    plan: () =>
      makePlan('Opening', [
        step('mount', { text: 'Mounting card…' }),
        step('boot', { text: 'Loading fw.syx…' }),
        step('note'),
        step('discardWorking'),
      ]),
    perform: async (s, { job }) => void (contexts[s.kind] = job),
  });
  await made.executor.execute(command, made.hooks);
  expect(made.opened).toEqual([
    { scope: 'workspace', label: 'Opening', cancel: false },
    { scope: 'emulator', label: 'Loading fw.syx', cancel: true },
  ]);
  // each step gets the job of its stretch; a note joins the boot's, and the cleanup after the commit runs in none
  expect(contexts.mount).toBe(made.job);
  expect(contexts.boot).toBe(made.job);
  expect(made.job.progress).toHaveBeenNthCalledWith(1, undefined, 'Mounting card…');
});

test('a plan with no job performs its steps with none, and a job that is busy waits instead of failing', async () => {
  const seen: (JobHandle | undefined)[] = [];
  const bare = setup({
    plan: () => makePlan('Edit', [step('edit')], { job: false }),
    perform: async (_s, { job }) => void seen.push(job),
  });
  await bare.executor.execute(command, bare.hooks);
  expect(seen).toEqual([undefined]);

  const busy = setup({
    plan: () => makePlan('Saving', [step('persist')]),
    runJob: async () => {
      throw new JobBusyError('library');
    },
  });
  expect(await busy.executor.execute(command, busy.hooks)).toMatchObject({ kind: 'refused', why: 'wait' });
  expect(busy.performed).toEqual([]);
  expect(busy.logFailure).not.toHaveBeenCalled();
});
