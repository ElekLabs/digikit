// The Workspace menu: a real menu (MenuButton) over the workspace's commands. Rename opens a small popover with a name field. The
// commands are the ones in workspace-commands.ts, the same the native File menu carries.
import { Show, createSignal, untrack } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import Popover from '@digi/workbench-core/ui/menu/Popover.tsx';
import { Icon, WORKSPACE } from './icons';
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { WorkspaceSession } from './session/session';
import { commandOf, type WorkspaceCommandId } from './workspace-commands';
import { workspaceMenuHeader, workspaceMenuItems, type WorkspaceMenuState } from './workspace-menu-items';
import './workspace-menu.css';

export interface WorkspaceMenuApi {
  rename(): void;
}

export default function WorkspaceMenu(props: {
  workspace: WorkspaceSession;
  platform: Platform;
  watching(): boolean;
  firmwarePath(): string | undefined;
  toggleWatching(): void;
  canLoadSampleFolder(): boolean;
  api?: (api: WorkspaceMenuApi) => void;
}) {
  const s = untrack(() => props.workspace);
  const [renaming, setRenaming] = createSignal(false);
  const [trigger, setTrigger] = createSignal<HTMLButtonElement>();
  let field: HTMLInputElement | undefined;
  const rename = () => {
    setRenaming(true);
    queueMicrotask(() => {
      field?.focus();
      field?.select();
    });
  };
  props.api?.({ rename });

  const state = (): WorkspaceMenuState => {
    const saved = s.saved();
    const doc = saved?.document;
    return {
      platform: props.platform,
      explain: s.explain,
      name: s.name(),
      empty: s.empty(),
      saved: doc && {
        device: doc.device,
        target: doc.target === 'hardware' ? 'device' : 'emulator',
        firmwarePath: doc.emulator?.firmware.path || props.firmwarePath() || '',
        checkpointMs: doc.emulator?.resume?.savedMs,
        hasCheckpoint: !!doc.emulator?.card.checkpoint,
      },
      canLoadSampleFolder: props.canLoadSampleFolder(),
      edited: s.edited(),
      watching: props.watching(),
      recent: s.recent(),
    };
  };
  // every row submits its command: where the row is grey, the command refuses and does nothing
  const run = (id: WorkspaceCommandId) => {
    // Rename opens the popover first: its command is submitted with the name
    if (id === 'rename') s.act(commandOf(id), rename);
    else void s.submit(commandOf(id));
  };
  const items = () =>
    workspaceMenuItems(state(), {
      run,
      openRecent: (root) => void s.submit({ kind: 'open', root }),
      revert: () => void s.submit({ kind: 'revert' }),
      start: () => void s.submit({ kind: 'start' }),
      toggleWatching: props.toggleWatching,
      changeFirmware: () => void s.submit({ kind: 'changeFirmware' }),
      revealFirmware: () => void s.submit({ kind: 'revealFirmware' }),
      replaceCard: (kind) => void s.submit({ kind: 'replaceCard', source: kind }),
      exportCard: () => void s.submit({ kind: 'exportCard' }),
      revealCard: () => void s.submit({ kind: 'revealCard' }),
    });
  const header = () => workspaceMenuHeader(state());
  const commitName = () => {
    const value = field?.value.trim();
    if (value) void s.submit({ kind: 'rename', name: value });
    setRenaming(false);
    trigger()?.focus();
  };

  return (
    <div class="workbench-workspace">
      <MenuButton
        class="tb-btn workspace-trigger"
        label="Workspace"
        title={`Workspace ${s.name()}`}
        items={items()}
        onTrigger={(el) => {
          setTrigger(el);
          // the shortcut hints: the commands of this menu, the likeliest first
          el.setAttribute('data-shortcut-host', 'save open new save-as');
        }}
        header={
          <div class="workspace-menu-header">
            <div class="workspace-menu-name">
              {header().name}
              <Show when={header().edited}>
                <span class="workspace-menu-edited"> Edited</span>
              </Show>
            </div>
            <div class="workspace-menu-summary">{header().summary}</div>
          </div>
        }
      >
        <Icon d={WORKSPACE} />
        <span class="workspace-name">{s.name()}</span>
        <Show when={s.edited()}>
          <span class="edited-dot" role="img" aria-label="Edited" />
        </Show>
        <span class="caret" aria-hidden="true">
          ▾
        </span>
      </MenuButton>
      <Popover
        open={renaming()}
        anchor={trigger()}
        class="menu-popover workspace-rename"
        label="Rename Workspace"
        onOpenChange={(open) => {
          if (!open) setRenaming(false);
          else if (field) {
            // each opening starts from the current name, selected
            field.value = s.name();
            field.select();
          }
        }}
      >
        <input
          ref={field}
          aria-label="Workspace name"
          value={s.name()}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              commitName();
            } else if (e.key === 'Escape') {
              e.preventDefault();
              setRenaming(false);
              trigger()?.focus();
            }
          }}
        />
      </Popover>
    </div>
  );
}
