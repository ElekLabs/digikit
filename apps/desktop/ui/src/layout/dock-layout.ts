// The pure part of the workbench layout (dock.ts): what the bottom dock and the inspector hold, the built-in default, the check of a layout
// that came from outside (a file, the app default), and the steps that change one. Host tests: apps/desktop/ui/tests/layout/dock-layout.test.ts.
import { DOCK_MIN_PX } from './dock-core';
import { TABS, type InspectorTab } from './inspector-core';

/** What a side of the dock can show. */
export type Instrument = 'Scope' | 'Spectrum' | 'Performance' | 'Log';
export const INSTRUMENTS: readonly Instrument[] = ['Scope', 'Spectrum', 'Performance', 'Log'];

export const LAYOUT_VERSION = 2;
/** Below this window width the inspector starts folded (it would take a quarter of the window). */
export const WIDE_PX = 1100;
export const SPLIT_MIN = 0.2;
export const SPLIT_MAX = 0.8;
export const INSPECTOR_MIN_PX = 240;
export const INSPECTOR_MAX_PX = 720;
/** The inspector never takes more of the window's width than this share (the page keeps the rest). */
export const INSPECTOR_MAX_SHARE = 0.4;

/** One side of the dock: the instruments that live on it and the one it shows. */
export interface Side {
  tabs: Instrument[];
  active: Instrument;
}
/** Which instruments this target and host can show. */
export type Available = (instrument: Instrument) => boolean;

/** The whole layout as a plain value: what is saved in a workspace's `layout.json` and as the app default. */
export interface Layout {
  version: typeof LAYOUT_VERSION;
  dock: {
    open: boolean;
    /** The height in px; none: the default share of the window. */
    height?: number;
    /** One side, or two side by side. Every instrument is on exactly one of them (`arrange`). */
    sides: Side[];
    /** The share of the dock's width the left side takes, when there are two. */
    split: number;
  };
  inspector: {
    open: boolean;
    tab: InspectorTab;
    /** The width in px; none: the width the tab gives. */
    width?: number;
  };
}

/**
 * The sides made whole, the one place that holds their rules: at most two; every instrument on exactly one side (a repeat is kept once, a
 * missing one goes to the first side); the tabs in the order of INSTRUMENTS; no empty side; the active instrument one of the side's tabs.
 */
function arrange(sides: readonly { tabs: readonly unknown[]; active?: unknown }[]): Side[] {
  const taken = new Set<Instrument>();
  const kept = sides.slice(0, 2).map(({ tabs, active }) => {
    const own = tabs.filter(isInstrument).filter((i) => !taken.has(i));
    own.forEach((i) => taken.add(i));
    return { own, active };
  });
  kept[0]!.own.push(...INSTRUMENTS.filter((i) => !taken.has(i)));
  return kept
    .filter(({ own }) => own.length > 0)
    .map(({ own, active }) => {
      const tabs = INSTRUMENTS.filter((i) => own.includes(i));
      return { tabs, active: tabs.find((i) => i === active) ?? tabs[0]! };
    });
}

export const builtInLayout = (wide: boolean): Layout => ({
  version: LAYOUT_VERSION,
  dock: { open: false, sides: arrange([{ tabs: [], active: 'Log' }]), split: 0.5 },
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

/** The sides of a saved dock: version 2 holds them; version 1 held what one or two panes showed. None when it names no instrument. */
function savedSides(version: unknown, dock: Record<string, unknown>): Side[] | undefined {
  if (version === 1) {
    const panes = Array.isArray(dock.panes) ? [...new Set(dock.panes.filter(isInstrument))] : [];
    const [left, right] = panes;
    if (!left) return undefined;
    // the right pane's instrument goes to the right side, all others stay on the left
    return arrange([
      { tabs: INSTRUMENTS.filter((i) => i !== right), active: left },
      ...(right ? [{ tabs: [right], active: right }] : []),
    ]);
  }
  if (version !== LAYOUT_VERSION || !Array.isArray(dock.sides)) return undefined;
  const sides = dock.sides.map((value) => {
    const side = record(value);
    return { tabs: Array.isArray(side?.tabs) ? (side.tabs as unknown[]) : [], active: side?.active };
  });
  return sides.some((side) => side.tabs.some(isInstrument)) ? arrange(sides) : undefined;
}

/**
 * A layout from outside, made safe: a number is clamped, an unknown instrument or tab is dropped, the sides are made whole (`arrange`). A layout
 * of version 1 is converted. What is not a layout gives none, so the caller keeps what it has.
 */
export function parseLayout(raw: unknown): Layout | undefined {
  const top = record(raw);
  const dock = record(top?.dock);
  const inspector = record(top?.inspector);
  if (!top || !dock || !inspector) return undefined;
  const sides = savedSides(top.version, dock);
  if (!sides || typeof dock.open !== 'boolean' || typeof inspector.open !== 'boolean') return undefined;
  const height = positive(dock.height);
  const width = positive(inspector.width);
  const tab = (TABS as unknown[]).includes(inspector.tab) ? (inspector.tab as InspectorTab) : 'memory';
  return {
    version: LAYOUT_VERSION,
    dock: {
      open: dock.open,
      ...(height ? { height: clampHeight(height) } : {}),
      sides,
      split: clampSplit(typeof dock.split === 'number' ? dock.split : 0.5),
    },
    inspector: { open: inspector.open, tab, ...(width ? { width: clampInspector(width) } : {}) },
  };
}

const withSides = (layout: Layout, sides: readonly Side[]): Layout => ({
  ...layout,
  dock: { ...layout.dock, sides: arrange(sides) },
});

/** The split ends: all tabs on one side, which shows `active`. */
const joined = (layout: Layout, active: Instrument): Layout => withSides(layout, [{ tabs: [...INSTRUMENTS], active }]);

/** What a side shows when its active tab leaves: the next available tab, else the one before; none when the side keeps no available one. */
function neighbour({ tabs, active }: Side, available: Available): Instrument | undefined {
  const at = tabs.indexOf(active);
  return [...tabs.slice(at + 1), ...tabs.slice(0, at).reverse()].find(available);
}

/** Side `side` shows `instrument`, one of its tabs. */
export function select(layout: Layout, side: number, instrument: Instrument): Layout {
  const { sides } = layout.dock;
  if (!sides[side]?.tabs.includes(instrument) || sides[side].active === instrument) return layout;
  return withSides(
    layout,
    sides.map((s, i) => (i === side ? { ...s, active: instrument } : s)),
  );
}

/** `instrument` is showing: the dock opens, and the side it lives on shows it. */
export function show(layout: Layout, instrument: Instrument): Layout {
  const side = layout.dock.sides.findIndex((s) => s.tabs.includes(instrument));
  return select({ ...layout, dock: { ...layout.dock, open: true } }, side, instrument);
}

/**
 * The active tab of the one side goes to a new right side. Nothing changes unless each of the two sides then has an available view, so a
 * side never stands there with nothing to show.
 */
export function split(layout: Layout, available: Available): Layout {
  const [only, other] = layout.dock.sides;
  const next = neighbour(only!, available);
  if (other || !next || !available(only!.active)) return layout;
  return withSides(layout, [
    { tabs: only!.tabs.filter((i) => i !== only!.active), active: next },
    { tabs: [only!.active], active: only!.active },
  ]);
}

/**
 * The active tab of side `from` goes to the other side and shows there. The split ends when `from` keeps no available view (none left, or
 * only ones this host cannot show).
 */
export function move(layout: Layout, from: number, available: Available): Layout {
  const { sides } = layout.dock;
  const source = sides[from];
  if (sides.length < 2 || !source) return layout;
  const moved = source.active;
  const next = neighbour(source, available);
  if (!next) return joined(layout, moved);
  return withSides(
    layout,
    sides.map((s, i) =>
      i === from
        ? { tabs: s.tabs.filter((t) => t !== moved), active: next }
        : { tabs: [...s.tabs, moved], active: moved },
    ),
  );
}

/** The split ends: the right side's tabs go back to the left, which keeps what it shows. */
export function unsplit(layout: Layout): Layout {
  const [left, right] = layout.dock.sides;
  return right ? joined(layout, left!.active) : layout;
}

/** Stop showing `instrument`: the side that shows it ends (the other keeps what it shows); when it is the only side, the dock closes. */
export function hide(layout: Layout, instrument: Instrument): Layout {
  const { sides } = layout.dock;
  const at = sides.findIndex((s) => s.active === instrument);
  if (at < 0) return layout;
  if (sides.length < 2) return { ...layout, dock: { ...layout.dock, open: false } };
  return joined(layout, sides[1 - at]!.active);
}
