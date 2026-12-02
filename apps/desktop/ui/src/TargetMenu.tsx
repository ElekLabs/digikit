// The Target button of the title bar: the status dot and the target's name with its device and firmware version, and a menu to pick the
// emulator or a MIDI device. The list is the site pages' (target-choices.ts); the ports are scanned as in TargetSelect (port-list.ts).
import { Show, createMemo, type JSX } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { createPortList } from '@digi/workbench-core/ui/transfer/port-list.ts';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { connectionView } from '@digi/workbench-core/transfer/connection-core.ts';
import { targetLabel, sameTarget, type Target } from '@digi/workbench-core/transfer/target.ts';
import { targetChoices } from '@digi/workbench-core/transfer/target-choices.ts';
import { errorLine } from '@digi/workbench-core/modules/backend.ts';
import { CHIP, Icon } from './icons';

export default function TargetMenu(props: {
  disabled: boolean;
  /** The emulator's device and firmware ("DN2 1.12"), once a firmware runs. */
  emulatorDetail?: string;
  onError?: (message: string) => void;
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
  const items = (): MenuItem[] => {
    const c = choices();
    const t = target();
    const device = (port: string): MenuItem => ({
      kind: 'check',
      label: c.labels[port] ?? port,
      checked: t.kind === 'midi' && t.port === port,
      toggle: () => pick({ kind: 'midi', port }),
    });
    return [
      ...(c.emulator
        ? ([
            { kind: 'header', label: 'EMULATOR' },
            {
              kind: 'check',
              label: 'Emulator',
              checked: t.kind === 'emulator',
              detail: props.emulatorDetail,
              toggle: () => pick({ kind: 'emulator' }),
            },
            { kind: 'separator' },
          ] satisfies MenuItem[])
        : []),
      { kind: 'header', label: 'DEVICES' },
      ...(c.ports.length ? c.ports.map(device) : ([{ kind: 'info', label: 'No devices' }] satisfies MenuItem[])),
      { kind: 'separator' },
      { kind: 'action', id: 'rescan', label: 'Rescan Devices', run: () => void rescanButton() },
    ];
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
