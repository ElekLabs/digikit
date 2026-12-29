import { For, Show } from 'solid-js';
import {
  CHIP,
  DEVICE,
  FIRMWARE,
  FOLDER,
  Icon,
  INFO,
  MODULES,
  NAV_STROKE,
  SETTINGS,
  TRANSFER,
  WAVEFORM,
} from '../icons';
import type { Page } from '../page-core';
import './page-layout.css';

export default function Navigation(props: {
  /** Expanded with labels, or folded to icons (the title bar's sidebar toggle owns it). */
  open: boolean;
  page: Page;
  modules: readonly { id: string; name: string; icon?: string }[];
  moduleId: string;
  /** The host can read firmware databases. */
  explore?: boolean;
  onNavigate(page: Exclude<Page, 'module'>): void;
  onOpenModule(id: string): void;
  /** The sidebar's own fold arrow: the same state as the title bar's Sidebar button. */
  onToggle(): void;
  onAbout(): void;
  /** The About entry is pointed at or focused: a chance to load the scene before it is opened. */
  onAboutHover?(): void;
}) {
  return (
    <nav class="sidebar" classList={{ closed: !props.open }} aria-label="Pages">
      <div class="side-head">
        <button
          type="button"
          class="side-fold"
          aria-expanded={props.open}
          aria-label={props.open ? 'Fold sidebar' : 'Expand sidebar'}
          title={props.open ? 'Fold the sidebar to icons.' : 'Expand the sidebar.'}
          onClick={() => props.onToggle()}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path
              d="M10 3L5 8L10 13"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </button>
      </div>
      <span class="side-group">Workspace</span>
      <NavButton
        open={props.open}
        page={props.page}
        id="run"
        label="Device"
        icon={DEVICE}
        title="Play the device"
        go={props.onNavigate}
      />
      <NavButton
        open={props.open}
        page={props.page}
        id="dsp"
        label="DSP"
        icon={WAVEFORM}
        title="Review DSP quality reports"
        go={props.onNavigate}
      />
      <Show when={props.explore}>
        <NavButton
          open={props.open}
          page={props.page}
          id="explore"
          label="Explore"
          icon={CHIP}
          title="Browse the code of a firmware release"
          go={props.onNavigate}
        />
      </Show>
      <span class="side-group">Hardware</span>
      <NavButton
        open={props.open}
        page={props.page}
        id="transfer"
        label="Transfer"
        icon={TRANSFER}
        title="Send modules and files to the device"
        go={props.onNavigate}
      />
      <NavButton
        open={props.open}
        page={props.page}
        id="files"
        label="Files"
        icon={FOLDER}
        title="Show card files, sizes and free space"
        go={props.onNavigate}
      />
      <NavButton
        open={props.open}
        page={props.page}
        id="firmware"
        label="Firmware"
        icon={FIRMWARE}
        title="Patch and flash firmware, or restore stock"
        go={props.onNavigate}
      />
      <Show when={props.modules.length}>
        <span class="side-group">Modules</span>
        <For each={props.modules}>
          {(item) => (
            <button
              type="button"
              class="side"
              classList={{ on: props.page === 'module' && props.moduleId === item.id }}
              aria-current={props.page === 'module' && props.moduleId === item.id ? 'page' : undefined}
              aria-label={item.name}
              title={item.name}
              onClick={() => props.onOpenModule(item.id)}
            >
              <Icon d={item.icon ?? MODULES} width={NAV_STROKE} />
              <span>{item.name}</span>
            </button>
          )}
        </For>
      </Show>
      <button
        type="button"
        class="side settings-link"
        classList={{ on: props.page === 'settings' }}
        aria-current={props.page === 'settings' ? 'page' : undefined}
        aria-label="Settings"
        title="Settings"
        onClick={() => props.onNavigate('settings')}
      >
        <Icon d={SETTINGS} width={NAV_STROKE} />
        <span>Settings</span>
      </button>
      <button
        type="button"
        class="side about-link"
        aria-label="About"
        title="About"
        onPointerEnter={() => props.onAboutHover?.()}
        onFocus={() => props.onAboutHover?.()}
        onClick={() => props.onAbout()}
      >
        <Icon d={INFO} width={NAV_STROKE} />
        <span>About</span>
      </button>
    </nav>
  );
}

function NavButton(props: {
  open: boolean;
  page: Page;
  id: Exclude<Page, 'module' | 'settings'>;
  label: string;
  icon: string;
  title: string;
  go(page: Exclude<Page, 'module'>): void;
}) {
  return (
    <button
      type="button"
      class="side"
      classList={{ on: props.page === props.id }}
      aria-current={props.page === props.id ? 'page' : undefined}
      aria-label={props.label}
      title={props.open ? props.title : props.label}
      onClick={() => props.go(props.id)}
    >
      <Icon d={props.icon} width={NAV_STROKE} />
      <span>{props.label}</span>
    </button>
  );
}
