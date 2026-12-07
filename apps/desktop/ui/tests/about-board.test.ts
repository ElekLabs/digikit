// The light structural checks on one board; the full-size and multi-size cases are in about-board.integration.test.ts.
import { expect, test } from 'vitest';
import {
  bars,
  board,
  pointAt,
  waveform,
  type Board,
  type Point,
  type Rect,
  type Trace,
} from '../src/shell/about-board';

const chipFor = (w: number, h: number) => ({ x: w / 2, y: h * 0.42, scale: (0.38 * Math.min(w, h)) / 512 });
const keepOutFor = (w: number, h: number): Rect[] => {
  const chip = chipFor(w, h);
  const bottom = chip.y + 256 * chip.scale;
  return [{ x: w / 2 - 180, y: bottom + 8, w: 360, h: 102 }];
};
const make = (w: number, h: number, seed = 7): Board => board(w, h, chipFor(w, h), { seed, keepOut: keepOutFor(w, h) });
const center = (r: Rect): Point => ({ x: r.x + r.w / 2, y: r.y + r.h / 2 });
const inside = (p: Point, r: Rect) => p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h;

const W = 1400;
const H = 790;
const sample = make(W, H);

const cellOf = (b: Board, p: Point) =>
  `${Math.floor((p.x - b.origin.x) / b.pitch)},${Math.floor((p.y - b.origin.y) / b.pitch)}`;

/** Every grid cell a trace passes through, in order. */
function cells(b: Board, points: Point[]): string[] {
  const out: string[] = [cellOf(b, points[0]!)];
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1]!;
    const c = points[i]!;
    const steps = Math.round(Math.max(Math.abs(c.x - a.x), Math.abs(c.y - a.y)) / b.pitch);
    for (let s = 1; s <= steps; s++) {
      out.push(cellOf(b, { x: a.x + ((c.x - a.x) * s) / steps, y: a.y + ((c.y - a.y) * s) / steps }));
    }
  }
  return out;
}

const key = (p: Point) => `${Math.round(p.x * 100)},${Math.round(p.y * 100)}`;
const ends = (t: Trace) => [t.points[0]!, t.points[t.points.length - 1]!];

test('the same seed gives the same board, another seed a different one', () => {
  expect(make(W, H)).toEqual(sample);
  expect(make(W, H, 8).traces.length === sample.traces.length && make(W, H, 8).vias.length === sample.vias.length).toBe(
    false,
  );
});

test('every segment is horizontal, vertical or 45 degrees', () => {
  for (const trace of sample.traces) {
    expect(trace.points.length).toBeGreaterThanOrEqual(2);
    for (let i = 1; i < trace.points.length; i++) {
      const dx = Math.abs(trace.points[i]!.x - trace.points[i - 1]!.x);
      const dy = Math.abs(trace.points[i]!.y - trace.points[i - 1]!.y);
      expect(dx < 1e-6 || dy < 1e-6 || Math.abs(dx - dy) < 1e-6).toBe(true);
    }
  }
});

test('on one layer no two traces share a grid cell', () => {
  for (const layer of [0, 1]) {
    const owner = new Set<string>();
    for (const trace of sample.traces.filter((t) => t.layer === layer)) {
      for (const cell of cells(sample, trace.points)) {
        expect(owner.has(cell)).toBe(false);
        owner.add(cell);
      }
    }
    expect(owner.size).toBeGreaterThan(150);
  }
});

test('traces meet only at pads and vias: no junctions', () => {
  const vias = new Set(sample.vias.map(key));
  const pads = new Set([
    ...sample.pads.map((r) => key(center(r))),
    ...sample.parts.flatMap((p) => p.pads.map((r) => key(center(r)))),
  ]);
  const chip = chipFor(W, H);
  const half = 183 * chip.scale;
  const atChip = (p: Point) => Math.max(Math.abs(p.x - chip.x), Math.abs(p.y - chip.y)) - half < sample.pitch * 1.5;
  const count = (layer: number) => {
    const used = new Map<string, number>();
    for (const trace of sample.traces.filter((t) => t.layer === layer)) {
      for (const p of trace.points) used.set(key(p), (used.get(key(p)) ?? 0) + 1);
    }
    return used;
  };
  const layers = [count(0), count(1)];
  for (const trace of sample.traces) {
    const own = layers[trace.layer]!;
    const other = layers[1 - trace.layer]!;
    for (const p of trace.points) expect(own.get(key(p))).toBe(1);
    for (const p of ends(trace)) {
      if (vias.has(key(p))) expect(other.get(key(p))).toBe(1);
      else {
        expect(pads.has(key(p)) || atChip(p)).toBe(true);
      }
    }
  }
});

test('a via joins exactly one top trace end and one bottom trace end', () => {
  expect(sample.vias.length).toBeGreaterThan(5);
  for (const via of sample.vias) {
    const top = sample.traces.filter((t) => t.layer === 0 && ends(t).some((p) => key(p) === key(via)));
    const bottom = sample.traces.filter((t) => t.layer === 1 && ends(t).some((p) => key(p) === key(via)));
    expect([top.length, bottom.length]).toEqual([1, 1]);
  }
  expect(sample.traces.some((t) => t.layer === 1)).toBe(true);
});

test('the top layer runs mostly horizontal and the bottom mostly vertical', () => {
  const share = (layer: number, horizontal: boolean) => {
    let match = 0;
    let all = 0;
    for (const trace of sample.traces.filter((t) => t.layer === layer)) {
      for (let i = 1; i < trace.points.length; i++) {
        const dx = Math.abs(trace.points[i]!.x - trace.points[i - 1]!.x);
        const dy = Math.abs(trace.points[i]!.y - trace.points[i - 1]!.y);
        if (dx > 1e-6 && dy > 1e-6) continue;
        all += dx + dy;
        if (dy < 1e-6 === horizontal) match += dx + dy;
      }
    }
    return match / all;
  };
  expect(share(1, false)).toBeGreaterThan(0.5);
  expect(share(0, true) + share(0, false)).toBeCloseTo(1, 6);
});

test('nothing sits inside the keep-outs, the chip or the window margin', () => {
  const chip = chipFor(W, H);
  const half = 183 * chip.scale - 1;
  const box = { x: chip.x - half, y: chip.y - half, w: 2 * half, h: 2 * half };
  const forbidden = [...keepOutFor(W, H), box];
  const points = [
    ...sample.traces.flatMap((t) => t.points),
    ...sample.vias,
    ...sample.pads.map(center),
    ...sample.holes,
    ...sample.parts.flatMap((p) => [center(p.outline), ...p.pads.map(center)]),
  ];
  for (const p of points) {
    for (const rect of forbidden) expect(inside(p, rect)).toBe(false);
    expect(p.x).toBeGreaterThanOrEqual(12);
    expect(p.x).toBeLessThanOrEqual(W - 12);
    expect(p.y).toBeGreaterThanOrEqual(12);
    expect(p.y).toBeLessThanOrEqual(H - 12);
  }
});

test('most pins of the main chip start a bus, with hops from the chip', () => {
  const chip = chipFor(W, H);
  const half = 183 * chip.scale;
  const buses = new Map<number, number>();
  for (const trace of sample.traces) {
    expect(trace.hops).toBeGreaterThanOrEqual(1);
    if (trace.group !== undefined && trace.hops === 1 && trace.layer === 0) {
      const p = trace.points[0]!;
      if (Math.max(Math.abs(p.x - chip.x), Math.abs(p.y - chip.y)) - half < sample.pitch * 1.5) {
        buses.set(trace.group, (buses.get(trace.group) ?? 0) + 1);
      }
    }
  }
  expect(buses.size).toBeGreaterThanOrEqual(9);
  for (const count of buses.values()) expect(count).toBeGreaterThanOrEqual(1);
  for (const trace of sample.traces.filter((t) => t.group !== undefined && t.hops === 1)) {
    const p = trace.points[0]!;
    const gap = Math.max(Math.abs(p.x - chip.x), Math.abs(p.y - chip.y)) - half;
    if (gap < sample.pitch * 1.5) expect(gap).toBeGreaterThanOrEqual(0);
  }
});

test('the board has parts, passives at chip pins, power traces, holes and a few labels', () => {
  const kinds = new Set(sample.parts.map((p) => p.kind));
  for (const kind of ['chip', 'connector', 'capacitor'] as const) expect(kinds.has(kind)).toBe(true);
  expect(sample.holes.length).toBeGreaterThanOrEqual(2);
  expect(sample.holes.length).toBeLessThanOrEqual(4);
  expect(sample.labels.length).toBeGreaterThan(5);
  expect(sample.labels.length).toBeLessThan(40);
  const power = [sample, make(W, H, 3), make(W, H, 0x5eed)].map((b) => {
    const base = Math.min(...b.traces.map((t) => t.width));
    return b.traces.filter((t) => t.width > base * 2).length;
  });
  expect(Math.max(...power)).toBeGreaterThanOrEqual(1);
  expect(Math.max(...power)).toBeLessThanOrEqual(12);
});

test('pointAt runs from the start to the end and clamps', () => {
  for (const trace of sample.traces) {
    const last = trace.points[trace.points.length - 1]!;
    expect(pointAt(trace, 0)).toEqual(trace.points[0]);
    const end = pointAt(trace, trace.length);
    expect(end.x).toBeCloseTo(last.x, 6);
    expect(end.y).toBeCloseTo(last.y, 6);
    expect(pointAt(trace, trace.length + 50)).toEqual(pointAt(trace, trace.length + 100));
  }
});

test('bars stay within 6..44 and move smoothly', () => {
  for (let t = 0; t < 120; t += 0.37) {
    const now = bars(t);
    const next = bars(t + 0.016);
    expect(now).toHaveLength(7);
    now.forEach((h, i) => {
      expect(h).toBeGreaterThanOrEqual(6);
      expect(h).toBeLessThanOrEqual(44);
      expect(Math.abs(next[i]! - h)).toBeLessThan(1);
    });
  }
});

test('the waveform stays within 18 and moves smoothly', () => {
  for (let t = 0; t < 120; t += 0.37) {
    const now = waveform(t, 32);
    const next = waveform(t + 0.016, 32);
    expect(now).toHaveLength(32);
    now.forEach((y, i) => {
      expect(Math.abs(y)).toBeLessThanOrEqual(18);
      expect(Math.abs(next[i]! - y)).toBeLessThan(1);
    });
  }
});
