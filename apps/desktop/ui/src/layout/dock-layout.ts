// The pure part of the workbench layout (dock.ts): what the bottom dock and the inspector hold, the built-in default, the check of a layout
// that came from outside (a file, the app default), and the steps that change one. Host tests: apps/desktop/ui/tests/layout/dock-layout.test.ts.
import { DOCK_MIN_PX } from './dock-core';
import { TABS, type InspectorTab } from './inspector-core';

/** What a pane of the dock can show. */
export type Instrument = 'Scope' | 'Spectrum' | 'Performance' | 'Log';
export const INSTRUMENTS: readonly Instrument[] = ['Scope', 'Spectrum', 'Performance', 'Log'];

export const LAYOUT_VERSION = 1;
/** Below this window width the inspector starts folded (it would take a quarter of the window). */
export const WIDE_PX = 1100;
export const SPLIT_MIN = 0.2;
export const SPLIT_MAX = 0.8;
export const INSPECTOR_MIN_PX = 240;
export const INSPECTOR_MAX_PX = 720;
/** The inspector never takes more of the window's width than this share (the page keeps the rest). */
export const INSPECTOR_MAX_SHARE = 0.4;

/** The whole layout as a plain value: what is saved in a workspace's `layout.json` and as the app default. */
export interface Layout {
  version: typeof LAYOUT_VERSION;
  dock: {
    open: boolean;
    /** The height in px; none: the default share of the window. */
    height?: number;
    /** One or two panes, side by side, each with another instrument. */
    panes: Instrument[];
    /** The share of the dock's width the first pane takes, when there are two. */
    split: number;
  };
  inspector: {
    open: boolean;
    tab: InspectorTab;
    /** The width in px; none: the width the tab gives. */
    width?: number;
  };
}

export const builtInLayout = (wide: boolean): Layout => ({
  version: LAYOUT_VERSION,
  dock: { open: false, panes: ['Log'], split: 0.5 },
  inspector: { open: wide, tab: 'memory' },
});

const between = (n: number, low: number, high: number) => Math.min(high, Math.max(low, n));

export const clampSplit = (ratio: number): number =>
  Number.isFinite(ratio) ? between(ratio, SPLIT_MIN, SPLIT_MAX) : 0.5;
export const clampInspector = (px: number): number => Math.round(between(px, INSPECTOR_MIN_PX, INSPECTOR_MAX_PX));
/** The widest inspector for a window `windowPx` wide: the share of it, within the absolute limits (the minimum wins in a narrow window). */
export const inspectorMax = (windowPx: number): number =>
  Number.isFinite(windowPx)
    ? Math.max(INSPECTOR_MIN_PX, Math.min(INSPECTOR_MAX_PX, Math.floor(windowPx * INSPECTOR_MAX_SHARE)))
    : INSPECTOR_MAX_PX;
/** `px` kept within the inspector limits and the window's: also for a saved width when the window is narrower than the one it was made in. */
export const clampInspectorIn = (px: number, windowPx: number): number =>
  Math.round(between(px, INSPECTOR_MIN_PX, inspectorMax(windowPx)));
export const clampHeight = (px: number): number => Math.round(Math.max(DOCK_MIN_PX, px));

const positive = (value: unknown): number | undefined =>
  typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : undefined;
const isInstrument = (value: unknown): value is Instrument => (INSTRUMENTS as readonly unknown[]).includes(value);
const record = (value: unknown): Record<string, unknown> | undefined =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : undefined;

/**
 * A layout from outside, made safe: a number is clamped, an unknown instrument or tab is dropped, a pane repeated is shown once. Nothing that is
 * not a layout of this version gives one (none), so the caller keeps what it has.
 */
export function parseLayout(raw: unknown): Layout | undefined {
  const top = record(raw);
  const dock = record(top?.dock);
  const inspector = record(top?.inspector);
  if (!top || top.version !== LAYOUT_VERSION || !dock || !inspector) return undefined;
  const panes = Array.isArray(dock.panes) ? [...new Set(dock.panes.filter(isInstrument))].slice(0, 2) : [];
  if (panes.length === 0 || typeof dock.open !== 'boolean' || typeof inspector.open !== 'boolean') return undefined;
  const height = positive(dock.height);
  const width = positive(inspector.width);
  const tab = (TABS as unknown[]).includes(inspector.tab) ? (inspector.tab as InspectorTab) : 'memory';
  return {
    version: LAYOUT_VERSION,
    dock: {
      open: dock.open,
      ...(height ? { height: clampHeight(height) } : {}),
      panes,
      split: clampSplit(typeof dock.split === 'number' ? dock.split : 0.5),
    },
    inspector: { open: inspector.open, tab, ...(width ? { width: clampInspector(width) } : {}) },
  };
}

/** The first instrument no pane shows (what a new pane starts with). */
const unused = (panes: readonly Instrument[]): Instrument => INSTRUMENTS.find((i) => !panes.includes(i))!;

/** `instrument` is showing: the dock opens, and when no pane has it, it takes the second pane (the first when there is one pane). */
export function show(layout: Layout, instrument: Instrument): Layout {
  const { panes } = layout.dock;
  const next = panes.includes(instrument) ? panes : panes.length === 2 ? [panes[0]!, instrument] : [instrument];
  return { ...layout, dock: { ...layout.dock, open: true, panes: next } };
}

/** The dock shows a second pane. */
export function split(layout: Layout): Layout {
  const { panes } = layout.dock;
  if (panes.length >= 2) return layout;
  return { ...layout, dock: { ...layout.dock, panes: [...panes, unused(panes)] } };
}

/** Pane `index` goes; the last pane going closes the dock (its instrument stays for the next opening). */
export function closePane(layout: Layout, index: number): Layout {
  const { panes } = layout.dock;
  if (index < 0 || index >= panes.length) return layout;
  if (panes.length === 1) return { ...layout, dock: { ...layout.dock, open: false } };
  return { ...layout, dock: { ...layout.dock, panes: panes.filter((_, i) => i !== index) } };
}

/** Pane `index` shows `instrument`; when the other pane has it, the two swap. */
export function setPane(layout: Layout, index: number, instrument: Instrument): Layout {
  const { panes } = layout.dock;
  if (index < 0 || index >= panes.length || panes[index] === instrument) return layout;
  const next = [...panes];
  const other = next.indexOf(instrument);
  if (other >= 0) next[other] = next[index]!;
  next[index] = instrument;
  return { ...layout, dock: { ...layout.dock, panes: next } };
}
