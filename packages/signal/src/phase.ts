/** The unwrapped difference of two phases in a row of phases (radians): the largest |phase[k] - phase[0]| after unwrapping. */
export function phaseDrift(phases: readonly number[]): number {
  let prev = phases[0]!;
  let offset = 0;
  let worst = 0;
  for (const p of phases) {
    let d = p - prev;
    d -= 2 * Math.PI * Math.round(d / (2 * Math.PI));
    offset += d;
    prev = p;
    worst = Math.max(worst, Math.abs(offset));
  }
  return worst;
}
