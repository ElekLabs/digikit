// The run controls of the title bar, shown while the emulator is the target: Pause or Run, the Reload split button (its caret opens the
// boot options) and the Modules split button (its caret lists the modules on the card). A split button is one rounded shape with a divider.
import { Show, untrack, type JSX } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import { useFirmwareApp } from '@digi/workbench-core/transfer/app-context.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { Icon, MODULES, PAUSE, PLAY, RELOAD } from './icons';
import type { createEmulatorFirmware } from './emulator/firmware';
import { keyOf, modulesMenuItems, reloadMenuItems, reloadSummary, type ModulesMenuState } from './run-menu-items';

type RunFirmware = Pick<
  ReturnType<typeof createEmulatorFirmware>,
  | 'status'
  | 'source'
  | 'resumeOn'
  | 'workspaceOpen'
  | 'coldBoot'
  | 'chooseResume'
  | 'bootRuntime'
  | 'runtimeHere'
  | 'runtimePending'
  | 'bootDsp'
  | 'dspHere'
  | 'dspIsPending'
  | 'paused'
  | 'chooseRuntime'
  | 'chooseDsp'
  | 'reload'
  | 'reloadModules'
>;

const clock = (ms: number) => {
  const at = new Date(ms);
  return `${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`;
};

export default function RunControls(props: {
  firmware: RunFirmware;
  platform: Platform;
  device: string;
  busy: boolean;
  canPause: boolean;
  /** The open workspace has a checkpoint, and when it was written. */
  hasCheckpoint: boolean;
  checkpointMs?: number;
  loaded: ModulesMenuState['loaded'];
  onTogglePause(): void;
  onSaveDiagnostics(): void;
  /** Default Modules… in the Modules menu: the Settings page has them. */
  onEditDefaults(): void;
}): JSX.Element {
  const f = untrack(() => props.firmware);
  const { env } = useFirmwareApp();
  const pending = () => f.runtimePending() || f.dspIsPending();
  const summary = () =>
    reloadSummary({ restoreOn: f.resumeOn(), hasCheckpoint: props.hasCheckpoint, platform: props.platform });
  const canReload = () => !!f.source() && !props.busy;
  const canRebuild = () => !!f.status() && !props.busy;
  const pauseLabel = () => (f.paused() ? 'Run' : 'Pause');

  const reloadItems = () =>
    reloadMenuItems(
      {
        platform: props.platform,
        canReload: canReload(),
        canColdBoot: f.workspaceOpen() && !!f.status() && !props.busy,
        restoreOn: f.resumeOn(),
        checkpoint: props.hasCheckpoint && props.checkpointMs !== undefined ? clock(props.checkpointMs) : undefined,
        runtimeOn: f.bootRuntime(),
        runtimeHere: f.runtimeHere(),
        dspOn: f.bootDsp(),
        dspHere: f.dspHere(),
        pending: pending(),
        canDiagnostics: !!f.status(),
      },
      {
        reload: () => void f.reload('Reloaded at'),
        coldBoot: () => void f.coldBoot(),
        chooseRestore: f.chooseResume,
        chooseRuntime: f.chooseRuntime,
        chooseDsp: f.chooseDsp,
        saveDiagnostics: props.onSaveDiagnostics,
      },
    );
  const modulesItems = () =>
    modulesMenuItems(
      {
        platform: props.platform,
        canRebuild: canRebuild(),
        loaded: props.loaded,
        canEditDefaults: !!env.defaultModules && !!props.device,
      },
      { rebuild: () => void f.reloadModules(), defaults: props.onEditDefaults },
    );

  return (
    <>
      <button
        type="button"
        class="tb-btn icon"
        disabled={!props.canPause}
        aria-label={pauseLabel()}
        title={`${pauseLabel()} (${keyOf('pause', props.platform)})`}
        onClick={() => props.onTogglePause()}
      >
        <Icon d={f.paused() ? PLAY : PAUSE} />
      </button>
      <span class="tb-split reload-split">
        <button
          type="button"
          class="tb-btn split-main"
          disabled={!canReload()}
          title={summary().tooltip}
          onClick={() => void f.reload('Reloaded at')}
        >
          <Icon d={RELOAD} />
          <span class="split-label">Reload</span>
          <span class="muted split-detail">{summary().detail}</span>
          <Show when={pending()}>
            <span class="pending-dot" role="img" aria-label="Reload to apply" />
          </Show>
        </button>
        <MenuButton class="tb-btn split-caret" label="Reload options" items={reloadItems()}>
          <span class="caret" aria-hidden="true">
            ▾
          </span>
        </MenuButton>
      </span>
      <span class="tb-split modules-split">
        <button
          type="button"
          class="tb-btn split-main"
          disabled={!canRebuild()}
          title={`Build changed modules and load them. ${keyOf('rebuild-modules', props.platform)}`}
          onClick={() => void f.reloadModules()}
        >
          <Icon d={MODULES} />
          <span class="split-label modules-label">Modules</span>
        </button>
        <MenuButton class="tb-btn split-caret" label="Modules options" items={modulesItems()}>
          <span class="caret" aria-hidden="true">
            ▾
          </span>
        </MenuButton>
      </span>
    </>
  );
}
