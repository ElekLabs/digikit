// The Settings page: a section index at the left and one column of sections at the right. The sections are SettingsGroups of SettingRows; the
// page keeps no state of its own besides the current section, and takes what it shows from the shell.
import { For, Show, createSignal, onCleanup, onMount } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import DefaultModules from '@digi/workbench-core/ui/firmware/DefaultModules.tsx';
import SettingRow from '@digi/workbench-core/ui/settings/SettingRow.tsx';
import SettingsGroup from '@digi/workbench-core/ui/settings/SettingsGroup.tsx';
import SettingsSubhead from '@digi/workbench-core/ui/settings/SettingsSubhead.tsx';
import { palettes, themes, type Appearance } from '../appearance';
import FirmwareSymbols from '../FirmwareSymbols';
import ImportedFolderSetting from '../ImportedFolderSetting';
import KeyboardShortcuts from '../KeyboardShortcuts';
import LayoutSettings from '../LayoutSettings';
import type { PaneCommandId } from '../view-commands';
import SettingsNav from './SettingsNav';
import { activeSection, sectionIds } from './settings-sections';
import './SettingsPage.css';

export interface SettingsPageProps {
  /** The page is on screen: the symbol lists are read then. */
  shown: boolean;
  host: Host;
  platform: Platform;
  appearance: Pick<Appearance, 'theme' | 'palette' | 'selectTheme' | 'selectPalette'>;
  startup: {
    loadOnStart(): boolean;
    chooseLoadOnStart(on: boolean): void;
    defaultRestore(): boolean;
    chooseDefaultRestore(on: boolean): void;
  };
  /** The device of the open workspace; the default modules are its. */
  device: string | undefined;
  layout: {
    panes: Record<PaneCommandId, boolean>;
    toggle(id: PaneCommandId): void;
    use(): void;
    reset(): void;
  };
  symbols: {
    source?: TargetBinding;
    imageRevision?: unknown;
    imageFor(source: TargetBinding): Promise<string | undefined>;
    targetName: string;
    openCatalog?(sha256: string): void;
  };
}

const SETTLE_MS = 600;

export default function SettingsPage(props: SettingsPageProps) {
  let page: HTMLElement | undefined;
  const [current, setCurrent] = createSignal<string | undefined>(sectionIds[0]);
  // a click on the index scrolls smoothly: the target stays the current section until the scroll has settled
  let lockedUntil = 0;
  let settle: ReturnType<typeof setTimeout> | undefined;
  const follow = () => {
    if (!page || page.hidden || performance.now() < lockedUntil) return;
    const top = page.getBoundingClientRect().top - page.scrollTop;
    const tops = sectionIds.map((id) => (document.getElementById(id)?.getBoundingClientRect().top ?? Infinity) - top);
    setCurrent(
      activeSection(sectionIds, {
        tops,
        scrollTop: page.scrollTop,
        viewportHeight: page.clientHeight,
        scrollHeight: page.scrollHeight,
      }),
    );
  };
  onMount(() => {
    let frame = 0;
    const onScroll = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(follow);
    };
    page?.addEventListener('scroll', onScroll, { passive: true });
    onCleanup(() => {
      cancelAnimationFrame(frame);
      clearTimeout(settle);
      page?.removeEventListener('scroll', onScroll);
    });
  });
  const go = (id: string) => {
    setCurrent(id);
    lockedUntil = performance.now() + SETTLE_MS;
    clearTimeout(settle);
    settle = setTimeout(follow, SETTLE_MS + 20);
    document.getElementById(id)?.scrollIntoView({
      block: 'start',
      behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
    });
  };
  return (
    <main class="settings-page" ref={page} hidden={!props.shown} aria-label="Settings">
      <div class="settings-layout">
        <SettingsNav current={current()} go={go} />
        <div class="settings-content">
          <h1 class="settings-title">Settings</h1>
          <SettingsGroup id="settings-appearance" title="Appearance">
            <SettingRow label="Theme">
              <select
                class="set-select"
                value={props.appearance.theme()}
                onChange={(event) => props.appearance.selectTheme(event.currentTarget.value)}
              >
                <For each={Object.entries(themes)}>{([id, label]) => <option value={id}>{label}</option>}</For>
              </select>
            </SettingRow>
            <SettingRow label="Palette">
              <select
                class="set-select"
                value={props.appearance.palette()}
                onChange={(event) => props.appearance.selectPalette(event.currentTarget.value)}
              >
                <For each={Object.entries(palettes)}>{([id, label]) => <option value={id}>{label}</option>}</For>
              </select>
            </SettingRow>
          </SettingsGroup>
          <SettingsGroup id="settings-workspaces" title="Workspaces">
            <SettingRow
              label="Reopen last workspace at start"
              description="Opens the workspace you used last. A hardware workspace selects its device."
            >
              <input
                type="checkbox"
                class="set-switch"
                checked={props.startup.loadOnStart()}
                onChange={(event) => props.startup.chooseLoadOnStart(event.currentTarget.checked)}
              />
            </SettingRow>
            <SettingsSubhead>New workspaces</SettingsSubhead>
            <SettingRow label="Restore checkpoint" description="Start new workspaces from their last checkpoint.">
              <input
                type="checkbox"
                class="set-switch"
                checked={props.startup.defaultRestore()}
                onChange={(event) => props.startup.chooseDefaultRestore(event.currentTarget.checked)}
              />
            </SettingRow>
            <SettingRow as="div" label="Default modules" description="Modules to install on a new workspace card.">
              <DefaultModules device={props.device} note="Modules to install on a new workspace card." />
            </SettingRow>
          </SettingsGroup>
          <LayoutSettings platform={props.platform} {...props.layout} />
          <KeyboardShortcuts platform={props.platform} />
          <ImportedFolderSetting host={props.host} platform={props.platform} />
          <Show when={props.host.symbols} keyed>
            {(symbols) => (
              <FirmwareSymbols
                shown={props.shown}
                symbols={symbols}
                platform={props.platform}
                reveal={props.host.shell.revealPath}
                {...props.symbols}
              />
            )}
          </Show>
        </div>
      </div>
    </main>
  );
}
