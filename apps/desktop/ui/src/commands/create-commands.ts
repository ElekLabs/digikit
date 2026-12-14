// The commands of one workbench, built once: the owners of the actions, the router over them, the key handler and the native menu. The
// shell takes what it needs (`router`, `onKey`) and builds none of it.
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { LayoutOwner } from '../layout/layout';
import type { WorkspaceSession } from '../session/session';
import { createCommandRouter, type ActionOwner } from './command-router';
import { specOf, type CommandId } from './command-table';
import { createKeyHandler } from './key-handler';
import { layoutActions } from './layout-actions';
import { bindNativeMenu } from './native-menu';
import { renameAction } from './rename-action';

export function createCommands(options: {
  platform: Platform;
  layout: LayoutOwner;
  /** None where there are no workspaces (the browser): the session commands are then disabled. */
  workspace: WorkspaceSession | undefined;
  /** The host's workspace port, with the native menu where the host is the app (macOS); none otherwise. */
  nativeMenuHost: WorkspaceHost | undefined;
  /** The preview in a browser (simulated emulator): its own keys (reload) stay the browser's outside the emulator page. */
  browserPreview: boolean;
  emulatorPage(): boolean;
  pause: ActionOwner;
  /** Open the Workspace menu's Rename popover. */
  openRename(): void;
  /** A modal question or a dialog is open: it keeps its keys. */
  blocked(): boolean;
  announce(text: string): void;
  report(error: unknown): void;
}) {
  const { platform, layout, workspace, nativeMenuHost, browserPreview, emulatorPage } = options;
  const router = createCommandRouter({
    session: workspace,
    announce: options.announce,
    owners: {
      ...layoutActions(layout),
      pause: options.pause,
      ...(workspace && { rename: renameAction(workspace, options.openRename) }),
    },
  });
  if (workspace && nativeMenuHost) {
    bindNativeMenu({ host: nativeMenuHost, router, recent: workspace.recent, report: options.report });
  }
  // the browser preview takes the menu's spec but draws no menu: the page keeps every key there
  const nativeMenu = platform === 'macos' && !!nativeMenuHost && !browserPreview;
  // the browser preview keeps its own reload keys outside the emulator page: the session's Run commands (Reload and the like) wait for it
  const keepsBrowserKey = (id: CommandId) =>
    browserPreview && !emulatorPage() && specOf(id).group === 'run' && !!specOf(id).session;
  const onKey = createKeyHandler({ router, platform, nativeMenu, blocked: options.blocked, declined: keepsBrowserKey });
  return { router, onKey };
}
