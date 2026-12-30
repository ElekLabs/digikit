// The MIDI ports the target pickers list, read when the picker opens, when the app asks for a scan (`portScan`) and by the rescan button.
// Shared by the site's TargetSelect and the desktop title bar's Target menu.
import { createEffect, createSignal, on, onMount } from 'solid-js';
import { errorLine } from '../../src/modules/backend.ts';
import { useTransferApp } from '../../src/transfer/app-context.ts';

export function createPortList(options: { onError?: (m: string) => void; reload?: () => number } = {}) {
  const app = useTransferApp();
  const { noteConnection } = app.connection;
  const { target, portScan } = app.target;
  const [ports, setPorts] = createSignal<string[]>([]);
  const rescan = async (): Promise<string[] | undefined> => {
    try {
      const names = await app.env.targets.ports();
      setPorts(names);
      // the port of the target is not listed any more: the device was unplugged
      const t = target();
      if (t.kind === 'midi' && !names.includes(t.port)) noteConnection({ type: 'closed' });
      return names;
    } catch (e) {
      options.onError?.(errorLine(e));
      return undefined;
    }
  };
  // The button also opens the link of a listed MIDI target again (a device that re-enumerated); the automatic rescan does not.
  const rescanButton = async () => {
    const names = await rescan();
    const t = target();
    if (!names || t.kind !== 'midi' || !names.includes(t.port)) return;
    try {
      await app.target.reconnect();
    } catch (e) {
      options.onError?.(errorLine(e));
    }
  };
  onMount(() => void rescan());
  createEffect(
    on(
      () => [options.reload?.(), portScan()],
      () => void rescan(),
      { defer: true },
    ),
  );
  return { ports, rescanButton };
}
