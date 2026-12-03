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
import { CHIP, Icon } from './icons';
import { targetMenuItems } from './target-menu-items';

export default function TargetMenu(props: {
  disabled: boolean;
  /** The emulator's device and firmware version, once a firmware runs. */
  emulatorDetail?: string;
  onError?: (message: string) => void;
  /** The open workspace's side of the menu (none: no workspace). */
  workspace?: {
    hasEmulator(): boolean;
    hardwareDetail(): string | undefined;
    warning(): string | undefined;
    setUpEmulator(): void;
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
    if (sameTarget(next, target())) return;
    void selectTarget(next).catch((e) => props.onError?.(errorLine(e)));
  };
  const name = () => {
    const t = target();
    return t.kind === 'emulator' ? 'Emulator' : t.kind === 'none' ? 'No device' : t.port;
  };
  const detail = () => (target().kind === 'emulator' ? props.emulatorDetail : undefined);
  const items = () => {
    const c = choices();
    return targetMenuItems(
      {
        current: target(),
        emulator: c.emulator,
        ports: c.ports,
        labels: c.labels,
        emulatorDetail: props.emulatorDetail,
        setUpEmulator: props.workspace ? !props.workspace.hasEmulator() : false,
        hardwareDetail: props.workspace?.hardwareDetail(),
        warning: props.workspace?.warning(),
      },
      {
        pick,
        setUpEmulator: () => props.workspace?.setUpEmulator(),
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
