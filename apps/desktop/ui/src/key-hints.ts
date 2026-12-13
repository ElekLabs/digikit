// The shortcut hints: hold the platform's primary modifier (Command on macOS, Control elsewhere) alone for a moment and small key caps
// show on the controls that have a shortcut. This file is the pure part: when the hints show, which shortcuts the held modifiers narrow them to, and which
// command a control shows. The DOM listeners are in key-hints-owner.ts, the caps in KeyHints.tsx. Key text comes from the shortcut table.
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { CommandId } from './commands/command-table';
import { shortcutTable } from './commands/shortcuts';

/** How long the modifier is held before the hints show. */
export const HINT_DELAY_MS = 400;

/** The modifiers held besides the primary one: a shortcut shows when its chord includes them. */
export interface HeldModifiers {
  shift: boolean;
  alt: boolean;
}

export interface ModifierEvent {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

// every key the platform reports as a modifier: pressing one of these is part of a hold, never a shortcut being used
const MODIFIER_KEYS = new Set([
  'Meta',
  'Control',
  'Shift',
  'Alt',
  'AltGraph',
  'CapsLock',
  'OS',
  'Fn',
  'FnLock',
  'Hyper',
  'Super',
]);

export interface KeyHintsMachine {
  keydown(event: ModifierEvent): void;
  keyup(event: ModifierEvent): void;
  /** A mouse press, the window losing focus or the page being hidden: hide, and wait for the next hold. */
  cancel(): void;
  /** The window has focus again: the machine is idle, whatever the keys did while it was away (a keyup that went to another app is lost). */
  focus(): void;
}

export interface KeyHintsOptions {
  platform: Platform;
  /** The setting. Read when the delay ends, so turning it off keeps the hints from showing. */
  enabled(): boolean;
  /** `undefined` hides the hints. Called again when Shift or Alt changes while they show. */
  onChange(held: HeldModifiers | undefined): void;
  delayMs?: number;
}

export function createKeyHints(options: KeyHintsOptions): KeyHintsMachine {
  const { platform, enabled, onChange, delayMs = HINT_DELAY_MS } = options;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let shown: HeldModifiers | undefined;
  // a key or a click happened during this hold: a shortcut is being used, so wait for the modifier to be released
  let spent = false;
  let current: HeldModifiers = { shift: false, alt: false };

  const stopTimer = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  };
  const hide = () => {
    stopTimer();
    if (!shown) return;
    shown = undefined;
    onChange(undefined);
  };
  // the primary modifier alone: the other platform's modifier would make it another chord
  const primaryOnly = (e: ModifierEvent) => (platform === 'macos' ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey);

  const follow = (e: ModifierEvent) => {
    if (!primaryOnly(e)) {
      spent = false;
      hide();
      return;
    }
    current = { shift: e.shiftKey, alt: e.altKey };
    if (shown) {
      if (shown.shift !== current.shift || shown.alt !== current.alt) {
        shown = current;
        onChange(current);
      }
      return;
    }
    if (spent || timer !== undefined) return;
    timer = setTimeout(() => {
      timer = undefined;
      if (spent || !enabled()) return;
      shown = current;
      onChange(current);
    }, delayMs);
  };

  return {
    keydown(e) {
      if (!MODIFIER_KEYS.has(e.key)) {
        spent = true;
        hide();
        return;
      }
      follow(e);
    },
    keyup(e) {
      if (MODIFIER_KEYS.has(e.key)) follow(e);
    },
    cancel() {
      spent = true;
      hide();
    },
    focus() {
      hide();
      spent = false;
      current = { shift: false, alt: false };
    },
  };
}

interface Accelerator {
  shift: boolean;
  alt: boolean;
}

const parse = (accelerator: string): Accelerator => {
  const parts = accelerator.split('+');
  return { shift: parts.includes('Shift'), alt: parts.includes('Alt') };
};

/**
 * The shortcut a control shows, as its full chord. A shortcut matches when its accelerator includes every held modifier (the primary
 * one is in all of them), so holding it alone shows every shortcut and holding more narrows the set. `ids` are the commands the control
 * runs or holds, best first: of those that match, the one with the fewest modifiers beyond the held ones wins, the earlier one on a tie,
 * so one control never shows two caps. Returns the command and its accelerator, or nothing.
 */
export function hintFor(
  ids: readonly CommandId[],
  held: HeldModifiers,
  platform: Platform,
): { id: CommandId; accelerator: string } | undefined {
  const table = shortcutTable(platform);
  let best: { id: CommandId; accelerator: string; extra: number } | undefined;
  for (const id of ids) {
    const entry = table.find((s) => s.id === id);
    if (!entry) continue;
    const a = parse(entry.accelerator);
    if ((held.shift && !a.shift) || (held.alt && !a.alt)) continue;
    const extra = Number(a.shift && !held.shift) + Number(a.alt && !held.alt);
    if (!best || extra < best.extra) best = { id, accelerator: entry.accelerator, extra };
  }
  return best && { id: best.id, accelerator: best.accelerator };
}

/** The commands a control shows: `data-shortcut` is the one it runs; `data-shortcut-host` lists the ones it holds (a menu), best first. */
export function idsOf(element: { dataset: DOMStringMap }): CommandId[] {
  const own = element.dataset.shortcut;
  const hosted = element.dataset.shortcutHost;
  return [...(own ? [own] : []), ...(hosted ? hosted.split(/\s+/).filter(Boolean) : [])] as CommandId[];
}

export interface CapBox {
  /** Centre of the control's box, and the bottom edge where the cap hangs. */
  centerX: number;
  bottom: number;
  width: number;
  height: number;
}

export interface Placed {
  left: number;
  top: number;
}

const GAP = 3;
const MARGIN = 4;

/**
 * Where the caps go: each just below its control, centred, inside the window. Caps on the same row that would overlap are pushed apart
 * from left to right, then back from the right edge.
 */
export function placeCaps(boxes: readonly CapBox[], viewport: { width: number; height: number }): Placed[] {
  const out: Placed[] = boxes.map((b) => ({
    left: b.centerX - b.width / 2,
    top: Math.max(MARGIN, Math.min(b.bottom + GAP, viewport.height - b.height - MARGIN)),
  }));
  const order = boxes.map((_, i) => i).sort((a, b) => out[a].left - out[b].left);
  const sameRow = (a: number, b: number) => Math.abs(out[a].top - out[b].top) < boxes[a].height;
  for (let k = 0; k < order.length; k++) {
    const i = order[k];
    out[i].left = Math.max(MARGIN, out[i].left);
    for (let j = k - 1; j >= 0; j--) {
      const p = order[j];
      if (!sameRow(p, i)) continue;
      out[i].left = Math.max(out[i].left, out[p].left + boxes[p].width + GAP);
      break;
    }
  }
  for (let k = order.length - 1; k >= 0; k--) {
    const i = order[k];
    out[i].left = Math.min(out[i].left, viewport.width - boxes[i].width - MARGIN);
    for (let j = k + 1; j < order.length; j++) {
      const n = order[j];
      if (!sameRow(n, i)) continue;
      out[i].left = Math.min(out[i].left, out[n].left - boxes[i].width - GAP);
      break;
    }
  }
  return out;
}
