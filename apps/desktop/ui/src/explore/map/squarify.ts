// A squarified treemap: rectangles whose areas are in proportion to their weights, filling one rectangle, as
// near to squares as the order allows.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The rectangle of each weight, in the order given. The weights are positive, the largest first. */
export function squarify(weights: readonly number[], into: Rect): Rect[] {
  let { x, y, w, h } = into;
  const total = weights.reduce((sum, weight) => sum + weight, 0);
  if (!(total > 0) || w <= 0 || h <= 0) return weights.map(() => ({ x, y, w: 0, h: 0 }));
  const scale = (w * h) / total;
  const rects: Rect[] = [];
  let at = 0;
  while (at < weights.length) {
    const side = Math.min(w, h);
    const first = weights[at]! * scale;
    let area = 0;
    let worst = Infinity;
    let end = at;
    // a row takes the next weight while that leaves it no further from squares
    while (end < weights.length) {
      const next = weights[end]! * scale;
      const sum = area + next;
      const ratio = Math.max((side * side * first) / (sum * sum), (sum * sum) / (side * side * next));
      if (ratio > worst) break;
      worst = ratio;
      area = sum;
      end++;
    }
    const thickness = area / side;
    let offset = 0;
    for (; at < end; at++) {
      const length = (weights[at]! * scale) / thickness;
      rects.push(
        w >= h ? { x, y: y + offset, w: thickness, h: length } : { x: x + offset, y, w: length, h: thickness },
      );
      offset += length;
    }
    if (w >= h) {
      x += thickness;
      w -= thickness;
    } else {
      y += thickness;
      h -= thickness;
    }
  }
  return rects;
}
