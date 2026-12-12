// What the run controls of the title bar say and offer, from the emulator's state: pure, so a test reads the decisions without a DOM.
// Shortcuts come from shortcuts.ts. Reopen last workspace at start and the default modules are on the Settings page. Restore checkpoint stays an app preference until the workspace takes it over.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { Explained } from './session/planner';
import { appCommands, type KeyedCommandId } from './shortcuts';

export const keyOf = (id: KeyedCommandId, platform: Platform) => formatShortcut(appCommands[id].accelerator, platform);

/** The Reload button: what it does at the moment, as a short detail and a tooltip. */
export function reloadSummary(input: { restoreOn: boolean; hasCheckpoint: boolean; platform: Platform }) {
  const key = keyOf('reload', input.platform);
  if (input.restoreOn && input.hasCheckpoint)
    return { detail: 'from checkpoint', tooltip: `Reload from the checkpoint. ${key}` };
  if (!input.restoreOn)
    return { detail: 'cold boot', tooltip: `Restore checkpoint is off. Reload does a cold boot. ${key}` };
  return { detail: 'cold boot', tooltip: `No checkpoint yet. Reload does a cold boot. ${key}` };
}

export interface ReloadMenuState {
  platform: Platform;
  /** What the planner says of Reload and Cold Boot now (`session/planner.ts`): grey with the reason when it refuses. */
  reload: Explained;
  coldBoot: Explained;
  restoreOn: boolean;
  /** Whether the workspace's restore choice can change now: a hold (an automatic checkpoint) refuses it, and the item says why. */
  restore: Explained;
  /** The time of the checkpoint ("14:32"), or undefined when there is none. */
  checkpoint?: string;
  runtimeOn: boolean;
  runtimeHere: boolean;
  dspOn: boolean;
  dspHere: boolean;
  pending: boolean;
  canDiagnostics: boolean;
}

export interface ReloadMenuActions {
  reload(): void;
  coldBoot(): void;
  chooseRestore(on: boolean): void;
  chooseRuntime(on: boolean): void;
  chooseDsp(on: boolean): void;
  saveDiagnostics(): void;
}

export function reloadMenuItems(s: ReloadMenuState, a: ReloadMenuActions): MenuItem[] {
  return [
    {
      kind: 'action',
      id: 'reload',
      label: 'Reload',
      shortcut: keyOf('reload', s.platform),
      disabled: !s.reload.enabled,
      detail: s.reload.reason,
      run: a.reload,
    },
    {
      kind: 'action',
      id: 'cold-boot',
      label: 'Cold Boot',
      shortcut: keyOf('cold-boot', s.platform),
      disabled: !s.coldBoot.enabled,
      detail: s.coldBoot.reason,
      run: a.coldBoot,
    },
    { kind: 'separator' },
    { kind: 'header', label: 'BOOT OPTIONS' },
    {
      kind: 'check',
      label: 'Restore checkpoint',
      checked: s.restoreOn,
      detail: s.checkpoint ?? 'none yet',
      disabled: s.restore.visible && !s.restore.enabled,
      title: s.restore.reason,
      toggle: () => a.chooseRestore(!s.restoreOn),
    },
    {
      kind: 'check',
      label: 'Load digikit runtime',
      checked: s.runtimeOn && s.runtimeHere,
      disabled: !s.runtimeHere,
      toggle: () => a.chooseRuntime(!s.runtimeOn),
    },
    {
      kind: 'check',
      label: 'Run DSP',
      checked: s.dspOn && s.dspHere,
      disabled: !s.dspHere,
      toggle: () => a.chooseDsp(!s.dspOn),
    },
    ...(s.pending ? [{ kind: 'info', label: 'Reload to apply.' } as const] : []),
    { kind: 'separator' },
    {
      kind: 'action',
      id: 'diagnostics',
      label: 'Save Diagnostics…',
      disabled: !s.canDiagnostics,
      run: a.saveDiagnostics,
    },
  ];
}

/** The kind of a loaded module, from what it registered: machines, effects, or both. */
export function moduleKind(m: { types: readonly unknown[]; effects: readonly unknown[] }): string {
  if (m.types.length && m.effects.length) return 'machine, effect';
  return m.types.length ? 'machine' : m.effects.length ? 'effect' : 'module';
}

export interface ModulesMenuState {
  platform: Platform;
  /** What the planner says of Rebuild Modules now. */
  rebuild: Explained;
  /** What the planner says of Update Card Modules now. */
  updateCard: Explained;
  loaded: readonly { name: string; types: readonly unknown[]; effects: readonly unknown[] }[];
  canEditDefaults: boolean;
}

export function modulesMenuItems(
  s: ModulesMenuState,
  a: { rebuild(): void; updateCard(): void; defaults(): void },
): MenuItem[] {
  return [
    {
      kind: 'action',
      id: 'rebuild-modules',
      label: 'Rebuild Modules',
      shortcut: keyOf('rebuild-modules', s.platform),
      disabled: !s.rebuild.enabled,
      detail: s.rebuild.reason,
      run: a.rebuild,
    },
    {
      kind: 'action',
      id: 'update-card-modules',
      label: 'Update Card Modules',
      disabled: !s.updateCard.enabled,
      detail: s.updateCard.reason,
      run: a.updateCard,
    },
    ...(s.loaded.length
      ? ([
          { kind: 'separator' },
          { kind: 'header', label: 'ON CARD' },
          ...s.loaded.map((m) => ({ kind: 'info', label: m.name, detail: moduleKind(m) }) as const),
        ] satisfies MenuItem[])
      : []),
    { kind: 'separator' },
    { kind: 'action', id: 'default-modules', label: 'Default Modules…', disabled: !s.canEditDefaults, run: a.defaults },
  ];
}
