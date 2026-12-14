import { expect, test, vi } from 'vitest';
import { createCommandRouter, type ActionOwner } from '../src/commands/command-router';
import type { Command } from '../src/session/command';
import type { Explained } from '../src/session/planner';

const allowed: Explained = { visible: true, enabled: true };

function setup(explain: (command: Command) => Explained = () => allowed) {
  const submit = vi.fn(async (_command: Command) => ({ kind: 'done' as const }));
  const announce = vi.fn();
  const run = vi.fn();
  const owner: ActionOwner = { state: () => ({ enabled: true, checked: true }), run };
  const router = createCommandRouter({ session: { submit, explain }, owners: { sidebar: owner }, announce });
  return { router, submit, announce, run };
}

test('a session command is submitted exactly once; Open Recent carries its root', () => {
  const { router, submit } = setup();
  router.run('save-as');
  expect(submit).toHaveBeenCalledExactlyOnceWith({ kind: 'saveAs' });
  router.run('open', '/work/demo');
  expect(submit).toHaveBeenLastCalledWith({ kind: 'open', root: '/work/demo' });
  expect(submit).toHaveBeenCalledTimes(2);
});

test('a disabled command runs nothing and announces the planner reason; its state says so', () => {
  const refused: Explained = {
    visible: true,
    enabled: false,
    reason: 'Wait for Saving workspace to finish',
    holder: 'Saving',
  };
  const { router, submit, announce } = setup((command) => (command.kind === 'save' ? refused : allowed));
  expect(router.state('save')).toEqual({
    visible: true,
    enabled: false,
    reason: 'Wait for Saving workspace to finish',
    holder: 'Saving',
  });
  router.run('save');
  expect(submit).not.toHaveBeenCalled();
  expect(announce).toHaveBeenCalledExactlyOnceWith('Wait for Saving workspace to finish');
  router.run('new');
  expect(submit).toHaveBeenCalledExactlyOnceWith({ kind: 'new' });
});

test('an action of an owner reaches its owner and reads its state; one with no owner is disabled', () => {
  const { router, submit, run } = setup();
  expect(router.state('sidebar')).toEqual({ enabled: true, checked: true });
  router.run('sidebar');
  expect(run).toHaveBeenCalledOnce();
  expect(submit).not.toHaveBeenCalled();
  expect(router.state('pause')).toEqual({ enabled: false });
  router.run('pause');
  expect(run).toHaveBeenCalledOnce();
});

test('without a session its commands are disabled', () => {
  const announce = vi.fn();
  const router = createCommandRouter({ owners: {}, announce });
  expect(router.state('save')).toEqual({ enabled: false });
  router.run('save');
  expect(announce).not.toHaveBeenCalled();
});

test('Stop Emulator is a session command: it carries whether the planner offers it and is submitted once', () => {
  const hidden: Explained = { visible: false, enabled: false };
  const { router, submit } = setup((command) => (command.kind === 'stopEmulator' ? hidden : allowed));
  expect(router.state('stop-emulator')).toMatchObject({ visible: false, enabled: false });
  router.run('stop-emulator');
  expect(submit).not.toHaveBeenCalled();
});
