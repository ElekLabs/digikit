// The layout owner: what is shown around the workbench. The bottom dock (open or closed, its height, one or two sides, the tabs on each and
// the split between them; Scope, Spectrum, Performance and Log each live on one side) and the inspector (open or folded, its tab and width) are one value,
// `layout()`, that a workspace saves in its own file (workspace-layout.ts) and `apply` takes back. The current layout is kept in the profile's
// storage, and so is the app default (`digikit.layoutDefault`). The sidebar (folded to icons or open) is the owner's too, but global: one
// value for the profile, outside `layout()`, so no workspace saves it and Reset Layout leaves it. Pure steps: dock-layout.ts.
// Host tests: tests/layout/layout-owner.test.ts.
import { createSignal } from 'solid-js';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import {
  builtInLayout,
  clampHeight,
  clampInspector,
  clampSplit,
  hide,
  move,
  parseLayout,
  select,
  show,
  split,
  unsplit,
  type Available,
  type Instrument,
  type Layout,
} from './dock-layout';
import type { InspectorTab } from './inspector-core';

const LAYOUT_KEY = 'digikit.layout';
const DEFAULT_KEY = 'digikit.layoutDefault';
const SIDEBAR_KEY = 'digikit.sidebar';

export function createLayout(storage: KeyValue, options: { wide?: boolean } = {}) {
  const builtIn = builtInLayout(options.wide ?? true);
  const stored = (key: string) => {
    const text = storage.get(key);
    if (text === null) return undefined;
    try {
      return parseLayout(JSON.parse(text));
    } catch {
      return undefined;
    }
  };
  const [state, setState] = createSignal<Layout>(stored(LAYOUT_KEY) ?? stored(DEFAULT_KEY) ?? builtIn);
  const [sidebar, setSidebar] = createSignal(storage.get(SIDEBAR_KEY) !== 'closed');
  const change = (layout: Layout) => {
    // through the check: an unset field is gone, not undefined
    const next = parseLayout(layout) ?? layout;
    setState(next);
    storage.set(LAYOUT_KEY, JSON.stringify(next));
  };
  const edit = (step: (layout: Layout) => Layout) => change(step(state()));
  const dock = (patch: Partial<Layout['dock']>) => edit((l) => ({ ...l, dock: { ...l.dock, ...patch } }));
  const inspector = (patch: Partial<Layout['inspector']>) =>
    edit((l) => ({ ...l, inspector: { ...l.inspector, ...patch } }));
  const setSidebarOpen = (open: boolean) => {
    setSidebar(open);
    storage.set(SIDEBAR_KEY, open ? 'open' : 'closed');
  };
  /** The layout a new or reset workspace starts with: the app default, else the built-in one. */
  const defaultLayout = () => stored(DEFAULT_KEY) ?? builtIn;

  return {
    sidebarOpen: sidebar,
    setSidebarOpen,
    toggleSidebar: () => setSidebarOpen(!sidebar()),
    open: () => state().dock.open,
    height: () => state().dock.height,
    sides: () => state().dock.sides,
    splitRatio: () => state().dock.split,
    /** The dock is open and a side shows `instrument`. */
    shows: (instrument: Instrument) => state().dock.open && state().dock.sides.some((s) => s.active === instrument),
    toggle: () => dock({ open: !state().dock.open }),
    setOpen: (open: boolean) => dock({ open }),
    /** Show `instrument`: the dock opens, and the side it lives on shows it. */
    show: (instrument: Instrument) => edit((l) => show(l, instrument)),
    /** Stop showing `instrument`: the side that shows it ends, and the dock closes when it was the only one. */
    hide: (instrument: Instrument) => edit((l) => hide(l, instrument)),
    /** Side `side` shows `instrument`, one of its tabs. */
    select: (side: number, instrument: Instrument) => edit((l) => select(l, side, instrument)),
    /** `split` would change something: one side, and each of two would have an available view. */
    canSplit: (available: Available) => split(state(), available) !== state(),
    split: (available: Available) => edit((l) => split(l, available)),
    /** The active tab of side `from` goes to the other side. */
    move: (from: number, available: Available) => edit((l) => move(l, from, available)),
    unsplit: () => edit(unsplit),
    /** The height in px (at least the dock's minimum; the window's own limit is the view's); none: the default. */
    setHeight: (px: number | undefined) => dock({ height: px === undefined ? undefined : clampHeight(px) }),
    setSplit: (ratio: number) => dock({ split: clampSplit(ratio) }),
    inspectorOpen: () => state().inspector.open,
    inspectorTab: (): InspectorTab => state().inspector.tab,
    /** The saved width (the view keeps it within its window: `clampInspectorIn`). */
    inspectorWidth: () => state().inspector.width,
    setInspectorOpen: (open: boolean) => inspector({ open }),
    toggleInspector: () => inspector({ open: !state().inspector.open }),
    setInspectorTab: (tab: InspectorTab) => inspector({ tab }),
    setInspectorWidth: (px: number | undefined) =>
      inspector({ width: px === undefined ? undefined : clampInspector(px) }),
    /** The whole layout, as a plain value that survives JSON. */
    layout: (): Layout => state(),
    /** Take a layout from outside; one that is not a layout is refused and nothing changes. */
    apply(raw: unknown): boolean {
      const layout = parseLayout(raw);
      if (!layout) return false;
      change(layout);
      return true;
    },
    defaultLayout,
    /** What the app starts a workspace with from now on: the layout as it is. */
    saveDefault: () => storage.set(DEFAULT_KEY, JSON.stringify(state())),
    /** The layout goes back to the default. */
    reset: () => change(defaultLayout()),
  };
}

export type LayoutOwner = ReturnType<typeof createLayout>;
