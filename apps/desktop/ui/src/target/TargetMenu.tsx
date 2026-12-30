// The Target button of the title bar: the status dot and the target's name with its device and firmware version, and a menu to pick the
// emulator or a MIDI device. The list is the site pages' (target-choices.ts); the ports are scanned as in TargetSelect (port-list.ts).
import { Show, createMemo, type JSX } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import { createPortList } from '@digi/workbench-core/ui/transfer/port-list.ts';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { connectionView } from '@digi/workbench-core/transfer/connection-core.ts';
import { targetLabel, sameTarget, type Target } from '@digi/workbench-core/transfer/target.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { targetChoices } from '@digi/workbench-core/transfer/target-choices.ts';
import { errorLine } from '@digi/workbench-core/modules/backend.ts';
import { CHIP, Icon } from '../icons';
import type { Command } from '../session/command';
import type { Explained } from '../session/planner';
import type { Lifecycle } from '../session/target/target';
import type { CommandRouter } from '../commands/command-router';
import { dotState, isStopped, targetMenuItems } from './target-menu-items';

/** No workspace, none of its items (Set Up Emulator, Firmware, Card). */
const NO_WORKSPACE: Explained = { visible: false, enabled: false };
const ENABLED: Explained = { visible: true, enabled: true };
const TARGET_BUSY: Explained = { visible: true, enabled: false, reason: 'Wait for the running job to finish' };

export default function TargetMenu(props: {
  disabled: boolean;
  /** The emulator's device and firmware version, once a firmware runs. */
  emulatorDetail?: string;
  onError?: (message: string) => void;
  platform: Platform;
  /** The commands of the workbench: Start and Stop Emulator are two of them, with the state and the route of the Run menu. */
  router: CommandRouter;
  /** What the Firmware and Card submenus read and toggle outside the session. */
  emulatorFiles?: {
    watching(): boolean;
    toggleWatching(): void;
    firmwarePath(): string | undefined;
    canLoadSampleFolder(): boolean;
  };
  /** The open workspace's side of the menu (none: no workspace). */
  workspace?: {
    explain(command: Command): Explained;
    /** Every pick is a command: where `explain` disables it, the command refuses and does nothing. */
    submit(command: Command): Promise<unknown>;
    hardwareDetail(): string | undefined;
    emulatorLifecycle(): Lifecycle;
    emulatorCardHeld(): boolean;
    warning(): string | undefined;
  };
}): JSX.Element {
  const app = useTransferApp();
  const { target, selectTarget } = app.target;
  const { ports, rescanButton } = createPortList({ onError: props.onError });
  const view = () => connectionView(app.connection.connection(), targetLabel(target()));
  const choices = createMemo(() =>
    targetChoices({ emulator: !!app.env.targets.emulator, ports: ports(), current: target() }),
  );
  const pick = (next: Target) => {
    if (!props.workspace && sameTarget(next, target())) return;
    void (props.workspace ? props.workspace.submit({ kind: 'selectTarget', target: next }) : selectTarget(next)).catch(
      (e) => props.onError?.(errorLine(e)),
    );
  };
  const name = () => {
    const t = target();
    return t.kind === 'emulator' ? 'Emulator' : t.kind === 'none' ? 'No device' : t.port;
  };
  const detail = () => (target().kind === 'emulator' ? props.emulatorDetail : undefined);
  const commandState = (id: 'start-emulator' | 'stop-emulator'): Explained => {
    const { visible, enabled, reason, holder } = props.router.state(id);
    return { visible: visible ?? false, enabled, ...(reason && { reason }), ...(holder && { holder }) };
  };
  const submit = (command: Command) => void props.workspace?.submit(command);
  // with no workspace nothing says the emulator is stopped
  const stopped = () =>
    !!props.workspace && isStopped(props.workspace.emulatorLifecycle(), props.workspace.emulatorCardHeld());
  const items = () => {
    const c = choices();
    return targetMenuItems(
      {
        current: target(),
        emulator: c.emulator,
        ports: c.ports,
        labels: c.labels,
        emulatorDetail: props.emulatorDetail,
        emulatorLifecycle: props.workspace?.emulatorLifecycle() ?? 'stopped',
        cardHeld: props.workspace?.emulatorCardHeld() ?? false,
        targetJob: app.jobs.busy('target') ? app.jobs.jobs().list.find((j) => j.group === 'target')?.label : undefined,
        // with no workspace there is no planner: a job on the target holds it
        pick: (next) =>
          props.workspace?.explain({ kind: 'selectTarget', target: next }) ??
          (app.jobs.busy('target') ? TARGET_BUSY : ENABLED),
        start: commandState('start-emulator'),
        stop: commandState('stop-emulator'),
        setUp: props.workspace?.explain({ kind: 'setUpEmulator' }) ?? NO_WORKSPACE,
        explain: (command) => props.workspace?.explain(command) ?? NO_WORKSPACE,
        platform: props.platform,
        watching: props.emulatorFiles?.watching() ?? false,
        firmwarePath: props.emulatorFiles?.firmwarePath(),
        canLoadSampleFolder: props.emulatorFiles?.canLoadSampleFolder(),
        hardwareDetail: props.workspace?.hardwareDetail(),
        warning: props.workspace?.warning(),
      },
      {
        pick,
        startEmulator: () => props.router.run('start-emulator'),
        stopEmulator: () => props.router.run('stop-emulator'),
        setUpEmulator: () => submit({ kind: 'setUpEmulator' }),
        toggleWatching: () => props.emulatorFiles?.toggleWatching(),
        changeFirmware: () => submit({ kind: 'changeFirmware' }),
        revealFirmware: () => submit({ kind: 'revealFirmware' }),
        replaceCard: (kind) => submit({ kind: 'replaceCard', source: kind }),
        exportCard: () => submit({ kind: 'exportCard' }),
        revealCard: () => submit({ kind: 'revealCard' }),
        rescan: () => void rescanButton(),
      },
    );
  };
  return (
    <MenuButton
      class="tb-btn target-trigger"
      label="Target"
      title={view().title}
      items={props.disabled ? [] : items()}
      disabled={props.disabled}
    >
      <span
        class={`status-dot ${dotState(view().state, target().kind, stopped())}`}
        role="status"
        aria-label={view().label}
      />
      <Show when={target().kind === 'emulator'}>
        <Icon d={CHIP} />
      </Show>
      <span class="target-name">{name()}</span>
      <Show when={detail()}>
        <span class="muted target-detail">{detail()}</span>
      </Show>
      <span class="caret" aria-hidden="true">
        ▾
      </span>
    </MenuButton>
  );
}
