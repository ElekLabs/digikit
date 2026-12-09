export interface Size {
  width: number;
  height: number;
}

/**
 * The scale to draw a screen at in an area: the largest integer N >= 1 with N * screen inside the area (pixel art stays crisp).
 * When even N = 1 does not fit, the fractional fit, so the screen never overflows.
 */
export function fitIntegerScale(area: Size, screen: Size): number {
  const fit = Math.min(area.width / screen.width, area.height / screen.height);
  if (!(fit > 0)) return 0;
  return fit < 1 ? fit : Math.floor(fit);
}
