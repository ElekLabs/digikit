import { expect, test } from 'vitest';
import type { Explained } from '../../src/session/planner';
import { modulesMenuItems, moduleKind, reloadMenuItems, reloadSummary } from '../../src/commands/run-menu-items';

test('Reload says what it does: a checkpoint, no checkpoint yet, or restore switched off', () => {
  const on = reloadSummary({ restoreOn: true, hasCheckpoint: true, platform: 'macos' });
  expect(on.detail).toBe('from checkpoint');
  expect(on.tooltip).toContain('⌘R');
  const none = reloadSummary({ restoreOn: true, hasCheckpoint: false, platform: 'linux' });
  expect(none.detail).toBe('cold boot');
  expect(none.tooltip).toContain('Ctrl+R');
  const off = reloadSummary({ restoreOn: false, hasCheckpoint: true, platform: 'macos' });
  expect(off.detail).toBe('cold boot');
  expect(off.tooltip).toContain('⌘R');
});

const noop = () => {};
const enabled: Explained = { visible: true, enabled: true };
const actions = {
  reload: noop,
  coldBoot: noop,
  chooseRestore: noop,
  chooseRuntime: noop,
  chooseDsp: noop,
  chooseLoadOnStart: noop,
  saveDiagnostics: noop,
};
const state = {
  platform: 'macos' as const,
  reload: enabled,
  coldBoot: enabled,
  restoreOn: true,
  restore: { visible: true, enabled: true },
  runtimeOn: true,
  runtimeHere: true,
  dspOn: true,
  dspHere: false,
  pending: false,
  canDiagnostics: true,
};

test('the reload menu lists the boot options, the pending note only when pending, and disables what the device lacks', () => {
  const items = reloadMenuItems(state, actions);
  expect(items.some((i) => i.kind === 'info')).toBe(false);
  const dsp = items.find((i) => i.kind === 'check' && i.label === 'Run DSP');
  expect(dsp).toMatchObject({ checked: false, disabled: true });
  const restore = items.find((i) => i.kind === 'check' && i.label === 'Restore checkpoint');
  expect(restore).toMatchObject({ checked: true, detail: 'none yet' });
  expect(reloadMenuItems({ ...state, pending: true }, actions).some((i) => i.kind === 'info')).toBe(true);
  // a restore choice the planner does not take is grey, hidden or not
  for (const visible of [true, false]) {
    const refused = reloadMenuItems({ ...state, restore: { visible, enabled: false, reason: 'why' } }, actions);
    expect(refused.find((i) => i.kind === 'check' && i.label === 'Restore checkpoint')).toMatchObject({
      disabled: true,
      title: 'why',
    });
  }
});

test('the modules menu leaves out ON CARD when nothing is loaded', () => {
  const base = { platform: 'macos' as const, rebuild: enabled, updateCard: enabled, canEditDefaults: true };
  const none = modulesMenuItems({ ...base, loaded: [] }, { rebuild: noop, updateCard: noop, defaults: noop });
  expect(none.some((i) => i.kind === 'header')).toBe(false);
  const some = modulesMenuItems(
    { ...base, loaded: [{ name: 'osc', types: [1], effects: [] }] },
    { rebuild: noop, updateCard: noop, defaults: noop },
  );
  expect(some).toContainEqual({ kind: 'info', label: 'osc', detail: 'machine' });
  expect(moduleKind({ types: [], effects: [] })).toBe('module');
});

test('Reload, Cold Boot and Rebuild are grey with the planner reason when it refuses', () => {
  const grey: Explained = { visible: true, enabled: false, reason: 'Wait for Uploading to finish' };
  const items = reloadMenuItems({ ...state, reload: grey, coldBoot: grey }, actions);
  expect(items.find((i) => i.kind === 'action' && i.id === 'reload')).toMatchObject({
    disabled: true,
    detail: grey.reason,
  });
  expect(items.find((i) => i.kind === 'action' && i.id === 'cold-boot')).toMatchObject({ disabled: true });
  const rebuild = modulesMenuItems(
    { platform: 'macos', rebuild: grey, updateCard: grey, loaded: [], canEditDefaults: true },
    { rebuild: noop, updateCard: noop, defaults: noop },
  );
  expect(rebuild.find((i) => i.kind === 'action' && i.id === 'rebuild-modules')).toMatchObject({ disabled: true });
});
