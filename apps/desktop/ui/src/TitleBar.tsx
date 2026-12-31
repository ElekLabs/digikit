// The title bar of the workbench, one for all platforms: the sidebar toggle and the name, the Workspace and Target menus, the run controls
// (emulator only) and the panel toggles. On macOS the window has no native title bar (`frame: 'overlay'`, tauri.conf.json): the bar leaves room
// for the traffic lights and is the drag region. Elsewhere (`native`) the system frame stays and the bar is plain. Pages talk to the
// target picked here (target.ts), so it sits above them. The ports are read when the window gets focus and every 10 s.
import { Show, children, onCleanup, onMount, type ComponentProps, type JSX } from 'solid-js';
import DigikitMark from '@digi/workbench-core/ui/brand/DigikitMark.tsx';
import { useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { canAutoRefresh, focusReadDue } from '@digi/workbench-core/transfer/refresh-core.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { INSPECTOR, INSTRUMENTS, SIDEBAR } from './icons';
import PanelToggle from './layout/PanelToggles';
import TargetMenu from './target/TargetMenu';
import type { CommandRouter } from './commands/command-router';
import './title-bar.css';

// the title bar reads the ports by itself on every page, slower than the Transfer page's poll
const RESCAN_MS = 10_000;

export type TitleBarFrame = 'overlay' | 'native';

export default function TitleBar(props: {
  frame: TitleBarFrame;
  platform: Platform;
  /** The panel toggles run, and say whether their panel is shown, through it. */
  router: CommandRouter;
  /** The Workspace menu (a MenuButton), or nothing where there is no workspace. */
  workspace?: JSX.Element;
  /** Work that goes on beside the page that shows: a recording. */
  status?: JSX.Element;
  /** The run controls, for the emulator target only. */
  run?: JSX.Element;
  /** The emulator's device and firmware version as one short label. */
  emulatorDetail?: string;
  onError?: (message: string) => void;
  /** The open workspace's side of the Target menu. */
  targetWorkspace?: ComponentProps<typeof TargetMenu>['workspace'];
  /** The emulator's firmware and card, for the Target menu's submenus. */
  targetEmulatorFiles?: ComponentProps<typeof TargetMenu>['emulatorFiles'];
}): JSX.Element {
  const app = useTransferApp();
  const { rescanTargets } = app.target;
  const transferBusy = app.state.busy;
  const jobBusy = app.jobs.busy;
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
  // the slot is built once: reading `props.workspace` twice would make two menus, and the shell's handle would hold the one that is not shown
  const workspace = children(() => props.workspace);
  return (
    <header class="titlebar" classList={{ overlay: overlay() }} data-tauri-drag-region={drag()}>
      <div class="titlebar-row" data-tauri-drag-region={drag()}>
        <PanelToggle icon={SIDEBAR} command="sidebar" router={props.router} platform={props.platform} />
        <span class="brand" data-tauri-drag-region={drag()}>
          <DigikitMark size={18} />
          digikit
        </span>
        <span class="tb-divider" data-tauri-drag-region={drag()} />
        <Show when={workspace()}>
          {workspace()}
          <span class="tb-sep" aria-hidden="true">
            ▸
          </span>
        </Show>
        {/* locked during a switch only; during a job on the target the menu opens and greys the rows that wait */}
        <TargetMenu
          disabled={app.target.switching()}
          emulatorDetail={props.emulatorDetail}
          onError={props.onError}
          workspace={props.targetWorkspace}
          emulatorFiles={props.targetEmulatorFiles}
          platform={props.platform}
          router={props.router}
        />
        <span class="sp" data-tauri-drag-region={drag()} />
        {props.status}
        {props.run}
        <span class="tb-divider" data-tauri-drag-region={drag()} />
        <PanelToggle icon={INSTRUMENTS} command="instruments" router={props.router} platform={props.platform} />
        <PanelToggle icon={INSPECTOR} command="inspector" router={props.router} platform={props.platform} />
      </div>
    </header>
  );
}
