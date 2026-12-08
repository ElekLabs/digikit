// The title bar of the workbench, one for all platforms: the sidebar toggle and the name, the Workspace and Target menus, the run controls
// (emulator only) and the panel toggles. On macOS the window has no native title bar (`frame: 'overlay'`, tauri.conf.json): the bar leaves room
// for the traffic lights and is the drag region. Elsewhere (`native`) the system frame stays and the bar is plain. Pages talk to the
// target picked here (target.ts), so it sits above them. The ports are read when the window gets focus and every 10 s.
import { Show, onCleanup, onMount, type ComponentProps, type JSX } from 'solid-js';
import DigikitMark from '@digi/workbench-core/ui/brand/DigikitMark.tsx';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { canAutoRefresh, focusReadDue } from '@digi/workbench-core/transfer/refresh-core.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { INSPECTOR, INSTRUMENTS, SIDEBAR } from './icons';
import PanelToggle from './PanelToggles';
import TargetMenu from './TargetMenu';
import { keyOf } from './run-menu-items';
import './title-bar.css';

// the title bar reads the ports by itself on every page, slower than the Transfer page's poll
const RESCAN_MS = 10_000;

export type TitleBarFrame = 'overlay' | 'native';

export default function TitleBar(props: {
  frame: TitleBarFrame;
  platform: Platform;
  sidebarOpen: boolean;
  instrumentsOpen: boolean;
  inspectorOpen: boolean;
  onToggleSidebar(): void;
  onToggleInstruments(): void;
  onToggleInspector(): void;
  /** The Workspace menu (a MenuButton), or nothing where there is no workspace. */
  workspace?: JSX.Element;
  /** The run controls, for the emulator target only. */
  run?: JSX.Element;
  /** The emulator's device and firmware version as one short label. */
  emulatorDetail?: string;
  onError?: (message: string) => void;
  /** The open workspace's side of the Target menu. */
  targetWorkspace?: ComponentProps<typeof TargetMenu>['workspace'];
}): JSX.Element {
  const app = useTransferApp();
  const { rescanTargets } = app.target;
  const transferBusy = app.state.busy;
  const jobBusy = app.jobs.busy;
  const locked = () => jobBusy('target') || app.target.switching();
  let lastFocus: number | undefined;
  const free = () => canAutoRefresh(document.visibilityState === 'visible', transferBusy()) && !jobBusy('target');
  const back = () => {
    const now = Date.now();
    if (!free() || !focusReadDue(lastFocus, now)) return;
    lastFocus = now;
    rescanTargets();
  };
  onMount(() => {
    window.addEventListener('focus', back);
    document.addEventListener('visibilitychange', back);
    const timer = window.setInterval(() => free() && rescanTargets(), RESCAN_MS);
    onCleanup(() => {
      window.removeEventListener('focus', back);
      document.removeEventListener('visibilitychange', back);
      window.clearInterval(timer);
    });
  });
  const overlay = () => props.frame === 'overlay';
  // Tauri starts a window drag from an element that carries the attribute itself, not from its children
  const drag = () => (overlay() ? true : undefined);
  return (
    <header class="titlebar" classList={{ overlay: overlay() }} data-tauri-drag-region={drag()}>
      <div class="titlebar-row" data-tauri-drag-region={drag()}>
        <PanelToggle
          label="Sidebar"
          icon={SIDEBAR}
          pressed={props.sidebarOpen}
          shortcut={keyOf('sidebar', props.platform)}
          command="sidebar"
          onToggle={props.onToggleSidebar}
        />
        <span class="brand" data-tauri-drag-region={drag()}>
          <DigikitMark size={18} />
          digikit
        </span>
        <span class="tb-divider" data-tauri-drag-region={drag()} />
        <Show when={props.workspace}>
          {props.workspace}
          <span class="tb-sep" aria-hidden="true">
            ▸
          </span>
        </Show>
        {/* a running install, upload or firmware flash keeps its target: the menu is locked until it ends */}
        <TargetMenu
          disabled={locked()}
          emulatorDetail={props.emulatorDetail}
          onError={props.onError}
          workspace={props.targetWorkspace}
        />
        <span class="sp" data-tauri-drag-region={drag()} />
        {props.run}
        <span class="tb-divider" data-tauri-drag-region={drag()} />
        <PanelToggle
          label="Instruments"
          icon={INSTRUMENTS}
          pressed={props.instrumentsOpen}
          shortcut={keyOf('instruments', props.platform)}
          command="instruments"
          onToggle={props.onToggleInstruments}
        />
        <PanelToggle
          label="Inspector"
          icon={INSPECTOR}
          pressed={props.inspectorOpen}
          shortcut={keyOf('inspector', props.platform)}
          command="inspector"
          onToggle={props.onToggleInspector}
        />
      </div>
    </header>
  );
}
