// The Target button of the title bar: the status dot and the target's name with its device and firmware version, and a menu to pick the
// emulator or a MIDI device. The list is the site pages' (target-choices.ts); the ports are scanned as in TargetSelect (port-list.ts).
import { Show, createMemo, type JSX } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import { createPortList } from '@digi/workbench-core/ui/transfer/port-list.ts';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { connectionView } from '@digi/workbench-core/transfer/connection-core.ts';
import { targetLabel, sameTarget, type Target } from '@digi/workbench-core/transfer/target.ts';
import { targetChoices } from '@digi/workbench-core/transfer/target-choices.ts';
import { errorLine } from '@digi/workbench-core/modules/backend.ts';
import { CHIP, Icon } from '../icons';
import type { Command } from '../session/command';
import type { Explained } from '../session/planner';
import type { Lifecycle } from '../session/target/target';
import type { CommandRouter } from '../commands/command-router';
import { targetMenuItems } from './target-menu-items';

/** No workspace, no Set Up Emulator. */
const NO_SET_UP: Explained = { visible: false, enabled: false };
const ENABLED: Explained = { visible: true, enabled: true };

export default function TargetMenu(props: {
  disabled: boolean;
  /** The emulator's device and firmware version, once a firmware runs. */
  emulatorDetail?: string;
  onError?: (message: string) => void;
  /** The commands of the workbench: Stop Emulator is one of them, with the state and the route of the Run menu. */
  router: CommandRouter;
  /** The open workspace's side of the menu (none: no workspace). */
  workspace?: {
    explain(command: Command): Explained;
    /** Every pick is a command: where `explain` disables it, the command refuses and does nothing. */
    submit(command: Command): Promise<unknown>;
    hardwareDetail(): string | undefined;
    emulatorLifecycle(): Lifecycle;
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
  const stopState = (): Explained => {
    const { visible, enabled, reason } = props.router.state('stop-emulator');
    return { visible: visible ?? false, enabled, ...(reason && { reason }) };
  };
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
        pick: (next) => props.workspace?.explain({ kind: 'selectTarget', target: next }) ?? ENABLED,
        stop: stopState(),
        setUp: props.workspace?.explain({ kind: 'setUpEmulator' }) ?? NO_SET_UP,
        hardwareDetail: props.workspace?.hardwareDetail(),
        warning: props.workspace?.warning(),
      },
      {
        pick,
        stopEmulator: () => props.router.run('stop-emulator'),
        setUpEmulator: () => void props.workspace?.submit({ kind: 'setUpEmulator' }),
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
      <span class={`status-dot ${view().state}`} role="status" aria-label={view().label} />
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
