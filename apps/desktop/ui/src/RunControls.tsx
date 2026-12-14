// The run controls of the title bar, shown while the emulator is the target: Pause or Run, the Reload split button (its caret opens the
// boot options) and the Modules split button (its caret lists the modules on the card). A split button is one rounded shape with a divider.
import { Show, createMemo, untrack, type JSX } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import { useFirmwareApp } from '@digi/workbench-core/transfer/app-context.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { Icon, MODULES, PAUSE, PLAY, RELOAD } from './icons';
import type { EmulatorControls } from './emulator/controls';
import type { EmulatorFirmware } from './emulator/firmware';
import type { CommandRouter } from './commands/command-router';
import { keyOf } from './commands/shortcuts';
import type { Command } from './session/command';
import type { Explained } from './session/planner';
import { modulesMenuItems, reloadMenuItems, reloadSummary, type ModulesMenuState } from './run-menu-items';

type RunFirmware = Pick<EmulatorFirmware, 'status' | 'runtimeHere' | 'dspHere' | 'paused'> &
  Pick<
    EmulatorControls,
    | 'resumeOn'
    | 'chooseResume'
    | 'bootRuntime'
    | 'runtimePending'
    | 'bootDsp'
    | 'dspIsPending'
    | 'chooseRuntime'
    | 'chooseDsp'
  >;

const clock = (ms: number) => {
  const at = new Date(ms);
  return `${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`;
};

export default function RunControls(props: {
  firmware: RunFirmware;
  platform: Platform;
  device: string;
  /** What the planner says of a command, and the one guard a handler acts through (`session/`). */
  session: { explain(command: Command): Explained; submit(command: Command): Promise<unknown> };
  /** The open workspace has a checkpoint, and when it was written. */
  hasCheckpoint: boolean;
  checkpointMs?: number;
  loaded: ModulesMenuState['loaded'];
  /** Pause, Reload and Rebuild Modules run, and say their state, through it. */
  router: CommandRouter;
  onSaveDiagnostics(): void;
  /** Default Modules… in the Modules menu: the Settings page has them. */
  onEditDefaults(): void;
}): JSX.Element {
  const f = untrack(() => props.firmware);
  const { env } = useFirmwareApp();
  const pending = () => f.runtimePending() || f.dspIsPending();
  const summary = () =>
    reloadSummary({ restoreOn: f.resumeOn(), hasCheckpoint: props.hasCheckpoint, platform: props.platform });
  const explain = (command: Command) => props.session.explain(command);
  const reload = () => props.router.state('reload');
  const rebuild = () => props.router.state('rebuild-modules');
  const doReload = () => props.router.run('reload');
  const doRebuild = () => props.router.run('rebuild-modules');
  const doUpdateCard = () => void props.session.submit({ kind: 'updateCardModules' });
  const pauseLabel = () => (f.paused() ? 'Run' : 'Pause');

  // a boolean memo: the status object is new on every poll, and the menu rebuilds only when this flips
  const hasStatus = createMemo(() => !!f.status());
  const reloadItems = () =>
    reloadMenuItems(
      {
        platform: props.platform,
        reload: reload(),
        coldBoot: props.router.state('cold-boot'),
        restoreOn: f.resumeOn(),
        restore: explain({ kind: 'setRestoreCheckpoint', restore: !f.resumeOn() }),
        checkpoint: props.hasCheckpoint && props.checkpointMs !== undefined ? clock(props.checkpointMs) : undefined,
        runtimeOn: f.bootRuntime(),
        runtimeHere: f.runtimeHere(),
        dspOn: f.bootDsp(),
        dspHere: f.dspHere(),
        pending: pending(),
        canDiagnostics: hasStatus(),
      },
      {
        reload: doReload,
        coldBoot: () => props.router.run('cold-boot'),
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
        rebuild: rebuild(),
        updateCard: explain({ kind: 'updateCardModules' }),
        loaded: props.loaded,
        canEditDefaults: !!env.defaultModules && !!props.device,
      },
      { rebuild: doRebuild, updateCard: doUpdateCard, defaults: props.onEditDefaults },
    );

  return (
    <>
      <button
        type="button"
        class="tb-btn icon"
        disabled={!props.router.state('pause').enabled}
        aria-label={pauseLabel()}
        data-shortcut="pause"
        title={`${pauseLabel()} (${keyOf('pause', props.platform)})`}
        onClick={() => props.router.run('pause')}
      >
        <Icon d={f.paused() ? PLAY : PAUSE} />
      </button>
      <span class="tb-split reload-split">
        <button
          type="button"
          class="tb-btn split-main"
          disabled={!reload().enabled}
          data-shortcut="reload"
          title={summary().tooltip}
          onClick={doReload}
        >
          <Icon d={RELOAD} />
          <span class="split-label">Reload</span>
          <span class="muted split-detail">{summary().detail}</span>
          <Show when={pending()}>
            <span class="pending-dot" role="img" aria-label="Reload to apply" />
          </Show>
        </button>
        <MenuButton
          class="tb-btn split-caret"
          label="Reload options"
          items={reloadItems()}
          onTrigger={(el) => el.setAttribute('data-shortcut-host', 'cold-boot')}
        >
          <span class="caret" aria-hidden="true">
            ▾
          </span>
        </MenuButton>
      </span>
      <span class="tb-split modules-split">
        <button
          type="button"
          class="tb-btn split-main"
          disabled={!rebuild().enabled}
          data-shortcut="rebuild-modules"
          title={`Build changed modules and load them. ${keyOf('rebuild-modules', props.platform)}`}
          onClick={doRebuild}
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
