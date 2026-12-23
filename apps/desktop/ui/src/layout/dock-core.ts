// The pure part of the bottom dock (InstrumentDock.tsx): its height in px. The dock is docked under the page and takes space from it: the
// browser keeps the floors (the dock's minimum, the page's minimum); a drag or an arrow key clamps against the measured work area.
// Host tests: apps/desktop/ui/tests/layout/dock.test.ts.

export const DOCK_MIN_PX = 120;
/** The page above the dock keeps at least this height (the banners above the work area are not part of it). */
export const PAGE_MIN_PX = 280;
/** Without a saved height the dock opens at this share of the work area. */
export const DOCK_DEFAULT_SHARE = 1 / 3;
/** What an arrow key moves the dock edge by, in px. */
export const DOCK_KEY_STEP = 24;

/** The saved height, or undefined when it is not a positive number. */
export function parseDock(raw: string | null | undefined): number | undefined {
  const n = Number(raw);
  return raw && Number.isFinite(n) && n > 0 ? n : undefined;
}

/** The tallest dock in a work area `workPx` tall: the page keeps its minimum; never below the dock's minimum. */
export const dockMax = (workPx: number): number => Math.max(DOCK_MIN_PX, Math.floor(workPx - PAGE_MIN_PX));

/** `height` kept between the minimum and the maximum. */
export const clampDock = (height: number, workPx: number): number =>
  Math.round(Math.min(dockMax(workPx), Math.max(DOCK_MIN_PX, height)));

/** The flex basis of the dock: the saved height, else the default share of the work area (the browser resolves it). */
export const dockBasis = (saved: number | undefined): string =>
  saved === undefined ? `${DOCK_DEFAULT_SHARE * 100}%` : `${saved}px`;

/** The height for a pointer at `clientY` when the dock's bottom edge is at `bottom`. */
export const dockAt = (clientY: number, bottom: number, workPx: number): number => clampDock(bottom - clientY, workPx);
