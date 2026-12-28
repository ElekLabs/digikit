// The run controls and the app's start over a fake workspace: the ticks go to the workspace's document while its card runs and are the next
// workspace's defaults otherwise; Reset, Choose file, the watcher and the start.
import { expect, test, vi } from 'vitest';
import { DSP_KEY } from '../src/dsp/dsp-core';
import type { ControlsWorkspace } from '../src/emulator/controls';
import { launch, mountFirmware } from './fixtures/firmware-harness';

const workspaceOf = (choices?: { runtime: boolean; dsp: boolean }) =>
  ({
    choices: () => choices,
    restoreCheckpoint: () => undefined,
    startup: vi.fn(async () => {}),
    newFromFirmware: vi.fn(async () => true),
    setRuntime: vi.fn(async () => {}),
    setDsp: vi.fn(async () => {}),
    setRestoreCheckpoint: vi.fn(async () => {}),
    sourceChanged: vi.fn(async () => {}),
    reload: vi.fn(async () => {}),
  }) as unknown as ControlsWorkspace & Record<string, ReturnType<typeof vi.fn>>;

test('a launch file and Choose file go to the workspace and load nothing here; a tick is the default of the next workspace until a card runs', async () => {
  const workspace = workspaceOf();
  const { controls, firmware, runtime, host, storage } = mountFirmware(
    { 'digikit.loadOnStart': 'on', [DSP_KEY]: 'on', 'digikit.bootRuntime': 'off' },
    undefined,
    undefined,
    { workspace },
  );
  runtime.firmwareInfo.mockResolvedValueOnce({ runtime: null, dsp: { enabled: true, flag: false } });
  await controls.applyLaunch({ ...launch, syx: '/tmp/launch.syx' });
  expect(workspace.startup).toHaveBeenCalledExactlyOnceWith({ ...launch, syx: '/tmp/launch.syx' }, true);
  // the launcher's one-time DSP flag wins over the saved preference, and is not saved
  expect(controls.bootDsp()).toBe(false);
  expect(storage.get(DSP_KEY)).toBe('on');
  host.replies['emu.pickSyx'] = '/tmp/chosen.syx';
  await controls.openFirmware();
  expect(workspace.newFromFirmware).toHaveBeenCalledExactlyOnceWith({ path: '/tmp/chosen.syx' });
  expect(runtime.loadPath).not.toHaveBeenCalled();

  controls.chooseRuntime(true);
  controls.chooseDsp(false);
  firmware.chooseLoadOnStart(true);
  expect(storage.get('digikit.bootRuntime')).toBe('on');
  expect(storage.get(DSP_KEY)).toBe('off');
  expect(workspace.setRuntime).not.toHaveBeenCalled();
});

test("while the workspace's card runs the ticks are the workspace's, not the default of the next one", async () => {
  const workspace = workspaceOf({ runtime: false, dsp: true });
  const { controls, firmware, storage } = mountFirmware({}, undefined, undefined, { workspace });
  expect(controls.bootRuntime()).toBe(false);
  expect(controls.bootDsp()).toBe(true);
  controls.chooseRuntime(true);
  controls.chooseDsp(false);
  expect(workspace.setRuntime).toHaveBeenCalledExactlyOnceWith(true);
  expect(workspace.setDsp).toHaveBeenCalledExactlyOnceWith(false);
  expect(storage.get('digikit.bootRuntime')).toBeNull();
  expect(firmware.defaultRuntime()).toBe(true);
});

test('Reset reloads the workspace card when one runs, and is the controller reset otherwise; none runs while the emulator job is busy', async () => {
  const workspace = workspaceOf({ runtime: true, dsp: false });
  const running = mountFirmware({}, undefined, undefined, { workspace });
  await running.controls.reset();
  expect(workspace.reload).toHaveBeenCalledExactlyOnceWith('Reset at');
  expect(running.runtime.restart).not.toHaveBeenCalled();

  const bare = mountFirmware({}, undefined, undefined, { workspace: workspaceOf() });
  await bare.controls.reset();
  expect(bare.runtime.restart).toHaveBeenCalledOnce();
});

test('the watcher tells the workspace only when the source file changed', async () => {
  const workspace = workspaceOf();
  const { controls } = mountFirmware({}, undefined, undefined, { workspace });
  await controls.pollSource();
  expect(workspace.sourceChanged).not.toHaveBeenCalled();
});

test("Restore checkpoint from the menu changes the open workspace alone, never a new workspace's default", () => {
  const none = workspaceOf();
  const without = mountFirmware({}, undefined, undefined, { workspace: none });
  without.controls.chooseResume(false);
  expect(without.firmware.defaultRestore()).toBe(true);
  const own = workspaceOf();
  own.restoreCheckpoint = vi.fn(() => true);
  const open = mountFirmware({}, undefined, undefined, { workspace: own });
  open.controls.chooseResume(false);
  expect(own.setRestoreCheckpoint).toHaveBeenCalledExactlyOnceWith(false);
  expect(open.firmware.defaultRestore()).toBe(true);
});
