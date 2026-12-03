// The Workspace menu: a real menu (MenuButton) over the workspace's commands. Rename opens a small popover with a name field. The
// commands are the ones in workspace-commands.ts, the same the native File menu carries.
import { Show, createSignal, untrack } from 'solid-js';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import Popover from '@digi/workbench-core/ui/menu/Popover.tsx';
import { Icon, WORKSPACE } from './icons';
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { createWorkspace } from './workspace';
import type { WorkspaceCommandId } from './workspace-commands';
import { workspaceMenuHeader, workspaceMenuItems, type WorkspaceMenuState } from './workspace-menu-items';
import './workspace-menu.css';

export interface WorkspaceMenuApi {
  rename(): void;
}

export default function WorkspaceMenu(props: {
  workspace: ReturnType<typeof createWorkspace>;
  platform: Platform;
  targetKind(): 'emulator' | 'device';
  watching(): boolean;
  firmwarePath(): string | undefined;
  toggleWatching(): void;
  openFirmware(): void;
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
      targetKind: props.targetKind(),
      name: s.name(),
      open: !!saved || s.draft(),
      saved: doc && {
        device: doc.device,
        target: doc.target === 'hardware' ? 'device' : 'emulator',
        hasEmulator: !!doc.emulator,
        firmwarePath: doc.emulator?.firmware.path || props.firmwarePath() || '',
        checkpointMs: doc.emulator?.resume?.savedMs,
        hasCheckpoint: !!doc.emulator?.card.checkpoint,
        attachments: doc.attachments,
      },
      mounted: !!s.card(),
      edited: s.edited(),
      disabled: s.disabled(),
      watching: props.watching(),
      recent: s.recent(),
    };
  };
  const run = (id: WorkspaceCommandId) => {
    const actions: Record<WorkspaceCommandId, () => unknown> = {
      new: s.newWorkspace,
      open: () => s.open(),
      save: s.save,
      'save-as': s.saveAs,
      rename,
      close: s.close,
      attach: s.attach,
    };
    void actions[id]();
  };
  const items = () =>
    workspaceMenuItems(state(), {
      run,
      openRecent: (root) => void s.open(root),
      revert: () => void s.revert(),
      start: () => void s.start(),
      toggleWatching: props.toggleWatching,
      changeFirmware: () => (s.saved() && !s.card() ? void s.locate() : props.openFirmware()),
      revealFirmware: () => void s.revealFirmware(),
      openAttachment: (index) => {
        const item = s.saved()?.document.attachments[index];
        if (item) void s.openAttachment(item);
      },
    });
  const header = () => workspaceMenuHeader(state());
  const commitName = () => {
    const value = field?.value.trim();
    if (value) s.setName(value);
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
        onTrigger={setTrigger}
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
