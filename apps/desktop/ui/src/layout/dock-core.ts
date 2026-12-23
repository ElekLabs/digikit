// The pure part of the bottom dock (InstrumentDock.tsx): its height in px, kept between a minimum and the height of the work area it floats
// over (it never covers the title bar). Host tests: apps/desktop/ui/tests/layout/dock.test.ts.

export const DOCK_MIN_PX = 120;
/** The default height: this share of the work area. */
export const DOCK_DEFAULT_SHARE = 0.3;
/** What an arrow key moves the dock edge by, in px. */
export const DOCK_KEY_STEP = 24;

/** The saved height, or undefined when it is not a positive number. */
export function parseDock(raw: string | null | undefined): number | undefined {
  const n = Number(raw);
  return raw && Number.isFinite(n) && n > 0 ? n : undefined;
}

/** The largest height for a work area `areaPx` tall (the dock floats over it); never below the minimum. */
export const dockMax = (areaPx: number): number => Math.max(DOCK_MIN_PX, Math.floor(areaPx));

/** `height` kept between the minimum and the maximum. */
export const clampDock = (height: number, areaPx: number): number =>
  Math.round(Math.min(dockMax(areaPx), Math.max(DOCK_MIN_PX, height)));

/** The height to start with: the saved one, else the default share of the work area. */
export const startDock = (saved: number | undefined, areaPx: number): number =>
  clampDock(saved ?? areaPx * DOCK_DEFAULT_SHARE, areaPx);

/** The height for a pointer at `clientY` when the dock's bottom edge is at `bottom`. */
export const dockAt = (clientY: number, bottom: number, areaPx: number): number => clampDock(bottom - clientY, areaPx);
