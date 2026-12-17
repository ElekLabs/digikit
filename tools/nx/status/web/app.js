// The dashboard page: draws /api/history and the /api/stream samples. No build step, no dependencies. Logic that
// can be tested lives in layout.js, reasons.js, headline.js and alertcards.js; this file is the drawing.
import { alertCards } from './alertcards.js';
import { tiles, verdict } from './headline.js';
import { formatQueue } from './queue.js';
import { laneLabel, sessionLabel, sessionRow } from './sessionsview.js';
import { topRow } from './topprocs.js';
import {
  KINDS,
  SORT_KEYS,
  duration,
  progressLabel,
  laneColorIndex,
  laneOrder,
  laneProgress,
  laneRows,
  lastPassMap,
  longestTasks,
  shortTarget,
  slotProgress,
  smoothWindowMs,
  smoothSamples,
  splitOther,
  OTHER_PREFIX,
  spreadLabels,
  stackStable,
  tickStep,
  ticks,
  WINDOWS,
  windowOptions,
  timeScale,
  valuesAt,
  visibleLanes,
} from './layout.js';
import {
  REASON_CLASSES,
  blockingSummary,
  classifyReason,
  describeReason,
  reasonCounts,
  waitReasonFor,
} from './reasons.js';

const $ = (id) => document.getElementById(id);
const esc = (s) =>
  String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const laneName = (lane) =>
  lane.startsWith(OTHER_PREFIX)
    ? lane === `${OTHER_PREFIX}rest`
      ? 'other, rest'
      : lane.slice(1)
    : lane
      ? lane.split('/').pop()
      : 'other';
const clock = (ms) => new Date(ms).toTimeString().slice(0, 8);
const kindsText = (kinds = {}) =>
  Object.entries(kinds)
    .filter(([, k]) => k.cpu >= 1)
    .toSorted((a, b) => b[1].cpu - a[1].cpu)
    .map(([name, k]) => `${name} ${(k.cpu / 100).toFixed(1)}${k.n > 1 ? ` (x${k.n})` : ''}`)
    .join(', ');
const REASON_NAME = Object.fromEntries(REASON_CLASSES);
const LEFT = 200; // gutter for lane names and axis labels, the same in every panel
const RIGHT = 170; // gutter for direct labels

const state = {
  history: undefined,
  samples: [],
  windowMin: 30,
  expanded: new Set(),
  openTasks: new Set(), // finished tasks drawn as per-test segments
  segments: new Map(), // task key -> segments fetched from /api/segments
  drill: undefined,
  hoverT: undefined,
  split: [], // pseudo-lane keys of the "other" CPU in the window (see splitOther)
  shown: undefined, // the window's samples with that split, for the readout
};
try {
  state.windowMin = WINDOWS.includes(Number(localStorage.getItem('window')))
    ? Number(localStorage.getItem('window'))
    : 30;
} catch {
  // storage is a convenience
}
const label = (m) => (m >= 120 ? `${m / 60} h` : `${m} min`);
// The buttons offered: 5 to 60 min, 2 h and 4 h once the buffer holds that much (the history says since when).
const sortState = { key: 'state', dir: 'asc' };
try {
  const saved = JSON.parse(localStorage.getItem('sort') ?? '{}');
  if (SORT_KEYS.some(([k]) => k === saved.key)) sortState.key = saved.key;
  if (saved.dir === 'desc') sortState.dir = 'desc';
} catch {
  // storage is a convenience
}
$('sort').innerHTML = SORT_KEYS.map(([k, name]) => `<option value="${k}">${name}</option>`).join('');
const syncSort = () => {
  $('sort').value = sortState.key;
  $('sortdir').textContent = sortState.dir === 'asc' ? '↑ ascending' : '↓ descending';
};
const saveSort = () => {
  try {
    localStorage.setItem('sort', JSON.stringify(sortState));
  } catch {
    // storage is a convenience
  }
  syncSort();
  drawTimeline();
};
$('sort').onchange = () => {
  sortState.key = $('sort').value;
  saveSort();
};
$('sortdir').onclick = () => {
  sortState.dir = sortState.dir === 'asc' ? 'desc' : 'asc';
  saveSort();
};
syncSort();

const syncWindow = () => {
  const h = state.history;
  const options = windowOptions(h?.oldest ? h.now - h.oldest : 0);
  const key = options.join();
  if ($('window').dataset.options !== key) {
    $('window').dataset.options = key;
    $('window').innerHTML = options.map((m) => `<button data-min="${m}">${label(m)}</button>`).join('');
  }
  for (const b of $('window').children)
    b.setAttribute('aria-pressed', String(Number(b.dataset.min) === state.windowMin));
};
syncWindow();
$('window').onclick = (e) => {
  const min = Number(e.target.dataset?.min);
  if (!min) return;
  state.windowMin = min;
  try {
    localStorage.setItem('window', String(min));
  } catch {
    // storage is a convenience
  }
  syncWindow();
  void refresh();
};

$('legend').innerHTML =
  `${KINDS.map(([k, label]) => `<span><i style="background:var(--k-${k})"></i>${label}</span>`).join('')}` +
  `<span>hatched = waiting for a slot, coloured by reason:</span>${REASON_CLASSES.map(
    ([k, label]) => `<span style="color:var(--r-${k})"><i class="hatch"></i><span class="muted">${label}</span></span>`,
  ).join('')}`;

// ---- tooltip of marks
const tip = $('tip');
const showTip = (event, text) => {
  tip.textContent = text;
  tip.hidden = false;
  tip.style.left = `${Math.min(event.clientX + 14, window.innerWidth - tip.offsetWidth - 8)}px`;
  tip.style.top = `${event.clientY + 16}px`;
};
document.addEventListener('mouseover', (e) => {
  const t = e.target.closest?.('[data-tip]');
  if (t) showTip(e, t.dataset.tip);
});
document.addEventListener('mousemove', (e) => {
  if (!tip.hidden && e.target.closest?.('[data-tip]')) showTip(e, tip.textContent);
});
document.addEventListener('mouseout', (e) => {
  if (!e.relatedTarget?.closest?.('[data-tip]')) tip.hidden = true;
});

const lastSample = () => state.samples.at(-1);

// ---- shared geometry: one x scale for the four panels
const geometry = () => {
  const now = lastSample().at;
  const from = now - state.windowMin * 60_000;
  const W = Math.max(720, $('plots').clientWidth);
  const plotW = W - LEFT - RIGHT;
  return {
    now,
    from,
    W,
    plotW,
    x: timeScale(from, now, LEFT, plotW),
    step: tickStep(state.windowMin),
  };
};
const grid = (g, y0, y1, labels = false, labelY = 11) =>
  ticks(g.from, g.now, g.step)
    .map(
      (t) =>
        `<line class="axis" x1="${g.x(t)}" x2="${g.x(t)}" y1="${y0}" y2="${y1}"/>${labels ? `<text class="muted-text" x="${g.x(t)}" y="${labelY}" text-anchor="middle">${clock(t).slice(0, 5)}</text>` : ''}`,
    )
    .join('');
const svgOf = (g, H, inner, defs = '') => `<svg viewBox="0 0 ${g.W} ${H}" height="${H}">${defs}${inner}</svg>`;
const stepPath = (pts) => pts.map(([x, y], i) => (i === 0 ? `M${x},${y}` : `H${x}V${y}`)).join('');

// Lane colours: the named lanes by their place in the stable order, the other processes grey.
const order = () =>
  laneOrder([
    ...(state.history?.lanes.map((l) => l.lane) ?? []),
    ...state.samples.flatMap((s) => Object.keys(s.laneCpu)),
  ]);
const isOther = (lane) => lane === '' || lane.startsWith(OTHER_PREFIX);
const laneColor = (lane) =>
  lane === '' || lane === `${OTHER_PREFIX}rest`
    ? 'var(--other)'
    : lane.startsWith(OTHER_PREFIX)
      ? `var(--x-${state.split.indexOf(lane) % 3})`
      : `var(--lane-${laneColorIndex(order(), lane) % 8})`;
const stackOrder = () => [...state.split, ...order()];

// ---- header: verdict, tiles, alert cards
const drawTop = () => {
  const s = lastSample();
  const h = state.history;
  $('clock').textContent = `${clock(s.at)} · ${s.cores} cores`;
  const v = verdict(s);
  const [head, ...rest] = v.text.split(': ');
  const cause = blockingSummary(s.waiting, s.emu);
  $('verdict').className = `verdict ${v.state}`;
  $('verdict').innerHTML =
    `<b>${esc(head)}</b><span>${esc(rest.join(': '))}</span><span class="why">${esc(`Why: ${s.why}`)}${cause ? esc(` (${cause})`) : ''}</span>`;
  const ctx = { mergeSlot: h?.mergeSlot, now: s.at };
  $('tiles').innerHTML = tiles(s, ctx)
    .map(
      (t) =>
        `<div class="tile ${t.state}"><div class="label"><span>${esc(t.label)}</span><span class="state">${{ ok: 'OK', warn: 'Watch', bad: 'Problem', idle: 'Idle' }[t.state]}</span></div><div class="value">${esc(t.value)}</div><div class="detail">${esc(t.detail)}</div></div>`,
    )
    .join('');
  const cards = alertCards(s, ctx);
  $('alerts').innerHTML = cards.length
    ? cards
        .map(
          (c) =>
            `<div class="acard ${c.level}"><b>${esc(c.title)}</b>${esc(c.body)}${c.next ? `<div class="next">${esc(c.next)}</div>` : ''}</div>`,
        )
        .join('')
    : '<div class="acard none">No alerts.</div>';
};

// ---- readout and crosshair
const drawReadout = () => {
  const h = state.history;
  const s = lastSample();
  if (!h || !s) return;
  const t = state.hoverT ?? s.at;
  const v = valuesAt(state.shown ?? state.samples, h.tasks, t, s.at, classifyReason);
  if (!v) return;
  const lanes = stackOrder()
    .filter((l) => (v.laneCpu[l] ?? 0) >= 0.05)
    .map(
      (l) =>
        `<span><i style="background:${laneColor(l)}"></i>${esc(laneName(l))} <b>${v.laneCpu[l].toFixed(1)}</b></span>`,
    )
    .join('');
  const waits = REASON_CLASSES.filter(([k]) => v.waiters[k] > 0)
    .map(([k, label]) => `${label} <b>${v.waiters[k]}</b>`)
    .join(', ');
  $('readout').innerHTML =
    `<span><b>${state.hoverT === undefined ? 'now ' : ''}${clock(v.at)}</b></span><span><b>${v.running}</b> tasks running</span>` +
    `<span>cores: ${lanes || 'idle'}</span><span>emulators budgeted <b>${v.emu.budgeted}</b>, actual <b>${v.emu.actual.toFixed(1)}</b> of ${v.emu.budget}</span>` +
    `<span>waiting: ${waits || 'none'}</span>`;
};
const plots = $('plots');
let g0;
plots.addEventListener('mousemove', (e) => {
  if (!g0) return;
  const rect = plots.getBoundingClientRect();
  const px = e.clientX - rect.left;
  if (px < LEFT || px > g0.W - RIGHT) {
    clearHover();
    return;
  }
  state.hoverT = g0.from + ((px - LEFT) / g0.plotW) * (g0.now - g0.from);
  $('cross').hidden = false;
  $('cross').style.left = `${px}px`;
  $('crosst').textContent = clock(state.hoverT);
  drawReadout();
});
const clearHover = () => {
  state.hoverT = undefined;
  $('cross').hidden = true;
  if (lastSample()) drawReadout();
};
plots.addEventListener('mouseleave', clearHover);
plots.addEventListener('click', (e) => {
  const lane = e.target.closest?.('[data-lane]')?.dataset.lane;
  if (lane !== undefined) {
    state.drill = state.drill === lane ? undefined : lane;
    drawDrill();
    return;
  }
  const task = e.target.closest?.('[data-task]')?.dataset.task;
  if (task !== undefined) return void toggleSegments(task);
  const q = e.target.closest?.('[data-queue]')?.dataset.queue;
  if (q !== undefined) {
    if (state.expanded.has(q)) state.expanded.delete(q);
    else state.expanded.add(q);
    drawTimeline();
  }
});

// ---- timeline
// A finished task opens into its tests (the reporter's records); the segments are fetched once.
const taskKey = (t) => [t.lane ?? '', t.id, t.start, t.end ?? ''].join('|');
const toggleSegments = async (key) => {
  if (state.openTasks.has(key)) state.openTasks.delete(key);
  else {
    state.openTasks.add(key);
    if (!state.segments.has(key)) {
      const [lane, task, start, end] = key.split('|');
      try {
        const res = await fetch(`/api/segments?${new URLSearchParams({ lane, task, from: start, to: end })}`);
        state.segments.set(key, await res.json());
      } catch {
        state.segments.set(key, []);
      }
    }
  }
  drawTimeline();
};
const ROW = 18; // pitch of a running or waiting row; finished rows are thinner
const DONE_ROW = 10;
const MAX_ROWS = 24; // rows drawn per lane; the rest is counted in its label
const pitchOf = (row) => (row.kind === 'done' ? DONE_ROW : ROW);
const waitInfo = (t, now) => {
  if (!(t.waitMs > 0 || t.state === 'waiting')) return undefined;
  const to = t.state === 'waiting' ? now : t.start + t.waitMs;
  const r = waitReasonFor(state.samples, t.lane, t.id, t.start, to);
  return {
    cls: r ? classifyReason(r.reason).cls : 'other',
    text: r ? describeReason(r.reason, r.emu) : 'no decision recorded',
  };
};
const hatchDefs = () =>
  `<defs>${REASON_CLASSES.map(
    ([k]) =>
      `<pattern id="hatch-${k}" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="var(--panel)" fill-opacity="0.7"/><line x1="0" y1="0" x2="0" y2="6" stroke="var(--r-${k})" stroke-width="3"/></pattern>`,
  ).join('')}</defs>`;
const fit = (text, px) => {
  const n = Math.floor((px - 8) / 5.6);
  return n < 4 ? '' : text.length > n ? `${text.slice(0, n - 1)}…` : text;
};

// Under a lane's name, one line per claude session working there: "title · name", as many as the row's height allows.
const sessionLines = (lane, y, height) => {
  if (lane.sessions.length === 0) return `<text class="muted-text" x="24" y="${y + 36}">no session</text>`;
  const fits = Math.max(1, Math.floor((height - 29) / 13));
  const shown = lane.sessions.length > fits ? fits - 1 : lane.sessions.length;
  const lines = lane.sessions.slice(0, shown).map((c) => sessionLabel(c));
  if (lane.sessions.length > shown) lines.push(`+${lane.sessions.length - shown} more`);
  return lines
    .map((t, i) => `<text class="muted-text" x="24" y="${y + 36 + i * 13}">${esc(fit(t, LEFT - 20) || t)}</text>`)
    .join('');
};

const drawTimeline = () => {
  const h = state.history;
  if (!h || !lastSample()) return;
  const g = geometry();
  g0 = g;
  const { now, from, x } = g;
  const tasks = h.tasks.filter((t) => (t.end ?? now) >= from);
  const runs = h.runs.filter((r) => (r.end ?? now) >= from);
  const activity = (lane) =>
    tasks.filter((t) => (t.lane ?? '') === lane && (t.state === 'running' || t.state === 'waiting')).length;
  const lanes = visibleLanes(h.lanes, tasks, runs).toSorted(
    (a, b) => activity(b.lane) - activity(a.lane) || a.name.localeCompare(b.name),
  );
  const lastPass = lastPassMap(h.tasks, lastSample().slots);
  const body = [];
  let y = 22;
  for (const lane of lanes) {
    const mine = tasks.filter((t) => (t.lane ?? '') === lane.lane);
    const allRows = laneRows(mine, now, state.expanded.has(lane.lane), { ...sortState, lastPass });
    const rows = allRows.slice(0, MAX_ROWS);
    const hidden = allRows.slice(MAX_ROWS).reduce((n, r) => n + r.tasks.length, 0);
    const offsets = rows.map((_, i) => rows.slice(0, i).reduce((a, r) => a + pitchOf(r), 0));
    for (const r of runs.filter((r) => (r.lane ?? '') === lane.lane)) {
      const x0 = x(r.start);
      const done = r.tasks ? r.tasks.ok + r.tasks.fail : 0;
      body.push(
        `<rect data-tip="${esc(`run: ${r.command}\n${done} tasks finished in its log\n${r.end ? 'ended' : 'running'}, started ${clock(r.start)}`)}" x="${x0}" y="${y + 2}" width="${Math.max(2, x(r.end ?? now) - x0)}" height="3" rx="1.5" fill="${laneColor(lane.lane)}" fill-opacity="0.8"/>`,
      );
    }
    const height = Math.max(
      offsets.length ? offsets.at(-1) + pitchOf(rows.at(-1)) + 14 : 14,
      42 + 13 * (Math.min(lane.sessions.length, 4) - 1 > 0 ? Math.min(lane.sessions.length, 4) - 1 : 0),
    );
    body.push(`<line class="rule" x1="0" x2="${g.W}" y1="${y + height}" y2="${y + height}"/>`);
    const running = mine.filter((t) => t.state === 'running').length;
    const waiting = mine.filter((t) => t.state === 'waiting').length;
    body.push(
      `<g class="lane-label" data-lane="${esc(lane.lane)}"><rect x="0" y="${y + 2}" width="${LEFT - 8}" height="${height - 4}" fill="transparent"/><circle cx="12" cy="${y + 17}" r="5" fill="${laneColor(lane.lane)}"/><text class="name" x="24" y="${y + 21}">${esc(fit(laneLabel(lane), LEFT - 20) || laneLabel(lane))}</text>${sessionLines(lane, y, height)}</g>`,
      `<text class="muted-text" x="${g.W - RIGHT + 8}" y="${y + 21}">${running} running${waiting ? ` · ${waiting} waiting` : ''}${hidden ? ` · ${hidden} older not drawn` : ''}</text>`,
    );
    rows.forEach((row, i) => {
      const ty = y + 8 + offsets[i];
      const bh = pitchOf(row) - 4;
      if (row.kind === 'queue') {
        const x0 = x(row.queue.since);
        const w = Math.max(24, x(now) - x0);
        const lw = (lastSample().waiting ?? []).filter((q) => q.lane === lane.lane);
        const counts = reasonCounts(lw);
        const main = Object.entries(counts)
          .filter(([k]) => k !== 'queue')
          .toSorted((a, b) => b[1] - a[1])[0];
        const cls = main && main[1] > 0 ? main[0] : lw.length ? 'queue' : 'other';
        const tipText = `${row.queue.count} waiting for an emulator slot\nlongest ${duration(row.queue.longestMs / 1000)}, since ${clock(row.queue.since)}\n${blockingSummary(lw, lastSample().emu) ?? 'no decision recorded'}\nclick to list them`;
        body.push(
          `<g class="queue" data-queue="${esc(lane.lane)}" data-tip="${esc(tipText)}"><rect x="${x0}" y="${ty}" width="${w}" height="${bh}" rx="3" fill="var(--r-${cls})" fill-opacity="0.18"/><rect x="${x0}" y="${ty}" width="${w}" height="${bh}" rx="3" fill="url(#hatch-${cls})"/><text class="bar-text" x="${x0 + 5}" y="${ty + 10}">${esc(`▸ ${row.queue.count} waiting, longest ${duration(row.queue.longestMs / 1000)}`)}</text></g>`,
        );
        return;
      }
      for (const t of row.tasks) {
        const x0 = x(t.start);
        const x1 = Math.max(x0 + 2, x(t.end ?? now));
        const w = x1 - x0;
        const info = waitInfo(t, now);
        const wait = t.state === 'waiting' ? w : t.waitMs ? Math.min(w, x(t.start + t.waitMs) - x0) : 0;
        const tipText = [
          t.id,
          laneName(t.lane),
          `${t.state}${t.waitMs && t.state !== 'waiting' ? `, waited ${duration(t.waitMs / 1000)} for a slot` : ''}`,
          info ? `wait: ${info.text}` : undefined,
          t.state === 'running' ? progressLabel(t.progress, now) : undefined,
          `${duration(((t.end ?? now) - t.start) / 1000)}  ${clock(t.start)}`,
          t.state !== 'running' && t.state !== 'waiting' ? 'click: per-test segments' : undefined,
        ]
          .filter(Boolean)
          .join('\n');
        const opacity = t.state === 'done' ? 0.4 : t.state === 'failed' ? 0.8 : 1;
        body.push(
          `<g data-tip="${esc(tipText)}"${t.state === 'done' || t.state === 'failed' ? ` data-task="${esc(taskKey(t))}"` : ''}>` +
            (t.state === 'waiting'
              ? `<rect x="${x0}" y="${ty}" width="${w}" height="${bh}" rx="3" fill="var(--r-${info.cls})" fill-opacity="0.18"/>`
              : `<rect x="${x0}" y="${ty}" width="${w}" height="${bh}" rx="3" fill="var(--k-${t.kind})" fill-opacity="${opacity}"/>`) +
            (wait > 0
              ? `<rect x="${x0}" y="${ty}" width="${wait}" height="${bh}" rx="3" fill="url(#hatch-${info?.cls ?? 'other'})"/>`
              : '') +
            (t.state === 'failed'
              ? `<rect x="${x0}" y="${ty}" width="${w}" height="${bh}" rx="3" fill="none" stroke="var(--bad)" stroke-width="2"/>`
              : '') +
            (state.segments.get(taskKey(t)) ?? [])
              .filter(() => state.openTasks.has(taskKey(t)))
              .map(
                (s) =>
                  `<rect data-tip="${esc(`${s.name}\n${s.state}, ${duration((s.end - s.start) / 1000)}${s.dsp ? ', used the DSP' : ''}`)}" x="${x(s.start)}" y="${ty}" width="${Math.max(1, x(s.end) - x(s.start))}" height="${bh}" fill="${s.state === 'passed' ? 'var(--k-' + t.kind + ')' : 'var(--bad)'}" fill-opacity="${s.dsp ? 1 : 0.6}" stroke="var(--panel)" stroke-width="0.5"/>`,
              )
              .join('') +
            (w >= 70 && bh >= 12 && t.state !== 'waiting'
              ? `<text class="bar-text" x="${x0 + wait + 4}" y="${ty + 10}">${esc(fit(t.state === 'running' && t.progress ? `${t.progress.k}/${t.progress.n} ${t.progress.name ?? ''}` : shortTarget(t.id), w - wait))}</text>`
              : '') +
            '</g>',
        );
      }
    });
    y += height;
  }
  const inner = `${grid(g, 16, y, true)}${body.join('')}<line x1="${x(now)}" x2="${x(now)}" y1="16" y2="${y}" stroke="var(--text)" stroke-opacity="0.5"/>`;
  $('timeline').innerHTML = lanes.length
    ? svgOf(g, y + 4, inner, hatchDefs())
    : '<p class="muted" style="padding:8px">no tasks in this window</p>';
  $('timeline').dataset.height = String(y);
};

// ---- waiting strip, emulator cores, CPU
const axisY = (g, H, top, bottom, max, step) => {
  const y = (v) => H - bottom - (Math.min(v, max) / max) * (H - top - bottom);
  let out = '';
  for (let v = 0; v <= max; v += step)
    out += `<line class="axis" x1="${LEFT}" x2="${LEFT + g.plotW}" y1="${y(v)}" y2="${y(v)}"/><text class="muted-text" x="${LEFT - 6}" y="${y(v) + 4}" text-anchor="end">${v}</text>`;
  return { y, out };
};
const rightLabels = (g, items, lo, hi) => {
  const ys = spreadLabels(
    items.map((i) => i.y),
    13,
    lo,
    hi,
  );
  return items
    .map(
      (it, i) =>
        `<line x1="${LEFT + g.plotW}" x2="${LEFT + g.plotW + 5}" y1="${it.y}" y2="${ys[i] - 3}" class="rule"/><text x="${LEFT + g.plotW + 8}" y="${ys[i] + 1}" ${it.dim ? 'class="muted-text"' : ''}><tspan fill="${it.color}" style="fill:${it.color}">●</tspan> ${esc(it.text)}</text>`,
    )
    .join('');
};

const drawStrip = (g, samples) => {
  const order4 = ['budget', 'machine', 'other', 'queue'];
  const series = samples.map((s) => ({ at: s.at, ...reasonCounts(s.waiting) }));
  const max = Math.max(1, ...series.map((p) => order4.reduce((a, k) => a + p[k], 0)));
  const H = 64;
  const { y, out } = axisY(g, H, 6, 6, max, max);
  const base = series.map(() => 0);
  const layers = order4.map((k) => {
    const lo = [...base];
    series.forEach((p, i) => {
      base[i] += p[k];
    });
    const top = series.map((p, i) => `${g.x(p.at)},${y(base[i])}`);
    const bottom = series.map((p, i) => `${g.x(p.at)},${y(lo[i])}`).reverse();
    return { k, poly: top.concat(bottom).join(' '), last: series.at(-1)[k], mid: (lo.at(-1) + base.at(-1)) / 2 };
  });
  const polys = layers
    .filter((l) => l.last > 0 || series.some((p) => p[l.k] > 0))
    .map(
      (l) =>
        `<polygon points="${l.poly}" fill="var(--r-${l.k})" fill-opacity="${l.k === 'queue' ? 0.5 : 0.85}" stroke="var(--panel)" stroke-width="1" data-tip="${esc(REASON_NAME[l.k])}"/>`,
    )
    .join('');
  const labels = rightLabels(
    g,
    layers
      .filter((l) => l.last > 0)
      .map((l) => ({ y: y(l.mid), text: `${REASON_NAME[l.k]} ${l.last}`, color: `var(--r-${l.k})` })),
    8,
    H - 6,
  );
  const none =
    max === 1 && series.every((p) => order4.every((k) => p[k] === 0))
      ? `<text class="muted-text" x="${LEFT + 8}" y="${H / 2 + 4}">nobody waited in this window</text>`
      : '';
  $('strip').innerHTML = svgOf(g, H, `${out}${grid(g, 4, H - 6)}${polys}${none}${labels}`);
};

const drawEmu = (g, raw, smooth) => {
  const budget = lastSample().emu.budget;
  const max = Math.max(4, Math.ceil(Math.max(budget, ...raw.map((s) => s.emu.budgeted)) / 4) * 4);
  const H = 130;
  const { y, out } = axisY(g, H, 8, 8, max, max > 12 ? 4 : 2);
  const gap = [];
  const top = [];
  const bottom = [];
  let best = { px: 0, at: 0 };
  raw.forEach((s, i) => {
    const b = s.emu.budgeted;
    const a = Math.min(smooth[i].emu.actual, b);
    const xs = g.x(s.at);
    const nx = i + 1 < raw.length ? g.x(raw[i + 1].at) : xs;
    top.push(`${xs},${y(b)}`, `${nx},${y(b)}`);
    bottom.push(`${xs},${y(a)}`, `${nx},${y(a)}`);
    const px = y(a) - y(b);
    if (px > best.px) best = { px, x: (xs + nx) / 2, y: (y(a) + y(b)) / 2, wide: true };
  });
  gap.push(`<polygon points="${top.concat(bottom.reverse()).join(' ')}" fill="var(--warn)" fill-opacity="0.22"/>`);
  const act = smooth.map((s) => `${g.x(s.at)},${y(s.emu.actual)}`);
  const actualArea = `<polygon points="${act.concat([`${g.x(smooth.at(-1).at)},${y(0)}`, `${g.x(smooth[0].at)},${y(0)}`]).join(' ')}" fill="var(--actual)" fill-opacity="0.55"/><polyline points="${act.join(' ')}" fill="none" stroke="var(--actual)" stroke-width="2"/>`;
  const stepPts = raw.map((s) => [g.x(s.at), y(s.emu.budgeted)]);
  const budgeted = `<path d="${stepPath(stepPts)}H${g.x(raw.at(-1).at)}" fill="none" stroke="var(--budgeted)" stroke-width="2"/>`;
  const cap = `<line x1="${LEFT}" x2="${LEFT + g.plotW}" y1="${y(budget)}" y2="${y(budget)}" stroke="var(--ok)" stroke-width="1" stroke-dasharray="6 3"/>`;
  const label =
    best.px >= 16
      ? `<text x="${best.x}" y="${best.y + 4}" text-anchor="middle" style="fill:var(--warn);font-weight:600">over-budgeted</text>`
      : '';
  const l = raw.at(-1).emu;
  const sl = smooth.at(-1).emu;
  const labels = rightLabels(
    g,
    [
      { y: y(budget), text: `budget ${budget}`, color: 'var(--ok)', dim: true },
      { y: y(l.budgeted), text: `budgeted ${l.budgeted}`, color: 'var(--budgeted)' },
      { y: y(sl.actual), text: `actual ${sl.actual.toFixed(1)}`, color: 'var(--actual)' },
    ],
    8,
    H - 8,
  );
  $('emu').innerHTML = svgOf(
    g,
    H,
    `${out}${grid(g, 6, H - 8)}${actualArea}${gap.join('')}${budgeted}${cap}${label}${labels}`,
  );
};

const drawCpu = (g, smooth) => {
  const s = lastSample();
  const H = 190;
  const max = s.cores;
  const { y, out } = axisY(g, H, 8, 20, max, max > 12 ? 4 : 2);
  const layers = stackStable(smooth, stackOrder());
  const polys = layers
    .map((l) => {
      const top = l.points.map((p) => `${g.x(p.x)},${y(p.y1)}`);
      const bottom = l.points.map((p) => `${g.x(p.x)},${y(p.y0)}`).reverse();
      return `<polygon points="${top.concat(bottom).join(' ')}" fill="${laneColor(l.lane)}" fill-opacity="${isOther(l.lane) ? 0.7 : 0.9}" stroke="var(--panel)" stroke-width="1" data-tip="${esc(laneName(l.lane))}"/>`;
    })
    .join('');
  const total = `<line x1="${LEFT}" x2="${LEFT + g.plotW}" y1="${y(max)}" y2="${y(max)}" stroke="var(--text)" stroke-opacity="0.6" stroke-dasharray="6 3"/>`;
  const others = (s.otherTop ?? []).map((t) => `${t.name} ${t.cores.toFixed(1)}`).join(', ');
  const items = layers
    .map((l) => ({ l, last: l.points.at(-1) }))
    .filter(({ last }) => last.y1 - last.y0 >= 0.05)
    .map(({ l, last }) => ({
      y: y((last.y0 + last.y1) / 2),
      text:
        l.lane === ''
          ? `other ${(last.y1 - last.y0).toFixed(1)}${others ? ` (${others})` : ''}`
          : `${laneName(l.lane)} ${(last.y1 - last.y0).toFixed(1)}`,
      color: laneColor(l.lane),
      dim: isOther(l.lane),
    }));
  const labels = rightLabels(
    g,
    [{ y: y(max), text: `${max} cores`, color: 'var(--text)', dim: true }, ...items],
    8,
    H - 20,
  );
  $('cpu').innerHTML = svgOf(g, H, `${out}${grid(g, 6, H - 20, true, H - 5)}${polys}${total}${labels}`);
};

const drawCharts = () => {
  const s = lastSample();
  if (!s) return;
  const g = geometry();
  g0 = g;
  const raw = state.samples.filter((p) => p.at >= g.from);
  if (raw.length < 2) return;
  const split = splitOther(raw, 3);
  state.split = split.keys;
  state.shown = split.samples;
  const smooth = smoothSamples(split.samples, smoothWindowMs(state.windowMin));
  drawStrip(g, raw);
  drawEmu(g, raw, smooth);
  drawCpu(g, smooth);
};

// ---- lane drill-down
const drawDrill = () => {
  const h = state.history;
  const s = lastSample();
  if (state.drill === undefined || !h || !s) {
    $('drill').innerHTML = '';
    return;
  }
  const lane = state.drill;
  const from = s.at - state.windowMin * 60_000;
  const mine = h.tasks.filter((t) => (t.lane ?? '') === lane && (t.end ?? s.at) >= from);
  const p = laneProgress(mine, s.at, lastPassMap(h.tasks, s.slots));
  const pct = (n) => (p.total ? (100 * n) / p.total : 0);
  const eta = p.etaMs
    ? `estimated finish ${clock(p.etaMs).slice(0, 5)} (in ${duration((p.etaMs - s.at) / 1000)}) from last-pass durations${p.unknown ? `; ${p.unknown} open tasks have no earlier pass and are not counted` : ''}`
    : p.running + p.waiting === 0
      ? 'nothing open in this lane'
      : 'no estimate: the open tasks have no earlier pass';
  const rows = longestTasks(mine, s.at)
    .map(
      (t) =>
        `<tr><td>${esc(t.id)}</td><td>${duration(t.ms / 1000)}</td><td>${esc(t.state)}${t.waitMs ? `, ${duration(t.waitMs / 1000)} waiting` : ''}</td></tr>`,
    )
    .join('');
  $('drill').innerHTML =
    `<button class="close" data-close>close</button><h2><i style="display:inline-block;width:10px;height:10px;border-radius:50%;background:${laneColor(lane)};margin-right:6px"></i>${esc(laneName(lane))} <small>${p.done} done, ${p.running} running, ${p.waiting} waiting of ${p.total} tasks in this window${p.failed ? `, ${p.failed} failed` : ''}</small></h2>
    <div class="progress"><i style="width:${pct(p.done - p.failed)}%;background:var(--ok)"></i><i style="width:${pct(p.failed)}%;background:var(--bad)"></i><i style="width:${pct(p.running)}%;background:var(--actual)"></i><i style="width:${pct(p.waiting)}%;background:var(--r-queue)"></i></div>
    <p class="muted">${esc(eta)}</p><table><tr><th>five longest tasks</th><th>time</th><th>state</th></tr>${rows}</table>`;
  $('drill').querySelector('[data-close]').onclick = () => {
    state.drill = undefined;
    drawDrill();
  };
};

// ---- slots, waiters, merge slot, gate runs
const drawSlots = () => {
  const s = lastSample();
  $('slots').innerHTML = s.slots.length
    ? s.slots
        .map((c) => {
          const p = slotProgress(c);
          return `<div class="cell${c.over ? ' over' : ''}"><b>${esc(c.target ?? `pid ${c.pid}`)}</b>
            <div class="sub">${esc(laneName(c.lane))} · ${esc(c.mode)} · budget ${c.cores} cores, actual ${(c.cpu / 100).toFixed(1)}</div>
            <div class="sub">${esc(kindsText(c.kinds))}</div>
            <div class="sub">${duration(c.ageS)}${c.lastPassS ? ` of ${duration(c.lastPassS)} last pass` : ' (no earlier pass)'}${c.over ? ` <span class="over-by">over by ${duration(c.overByS)}</span>` : ''}</div>
            <div class="bar"><i style="width:${Math.round(p.fraction * 100)}%"></i></div></div>`;
        })
        .join('')
    : '<p class="muted">no emulator holds a slot</p>';
  $('waiting').innerHTML = s.waiting.length
    ? `<table><tr><th>lane</th><th>target</th><th>mode</th><th>waited</th><th>reason</th></tr>${s.waiting
        .slice(0, 12)
        .map((w) => {
          const cls = classifyReason(w.reason).cls;
          return `<tr><td>${esc(laneName(w.lane))}</td><td>${esc(w.target ?? '?')}</td><td>${esc(w.mode)}</td><td>${duration(w.waitedS)}</td><td><span class="chip ${cls}">${esc(REASON_NAME[cls])}</span> ${esc(describeReason(w.reason, s.emu))}</td></tr>`;
        })
        .join('')}</table>${s.waiting.length > 12 ? `<p class="muted">and ${s.waiting.length - 12} more</p>` : ''}`
    : '<p class="muted">nobody waits</p>';
};

const drawProcs = () => {
  const rows = state.history?.top ?? [];
  $('procs').innerHTML = rows.length
    ? `<table><tr><th>process</th><th>cores</th><th>age</th><th>where</th></tr>${rows
        .map(topRow)
        .map(
          (r) =>
            `<tr${r.outside ? ' class="outside"' : ''}><td>${esc(r.name)}</td><td>${r.cores.toFixed(1)}</td><td>${r.age}</td><td>${esc(r.where)}</td></tr>`,
        )
        .join('')}</table>`
    : '<p class="muted">no process uses CPU</p>';
};

const drawSessions = () => {
  const h = state.history;
  const rows = (h?.sessions ?? []).map((c) => sessionRow(c, h.mergeSlot));
  $('sessions').innerHTML = rows.length
    ? `<table><tr><th>session</th><th>home</th><th>lanes now</th><th>runs</th></tr>${rows
        .map(
          (r) =>
            `<tr><td>${esc(r.label)}</td><td>${esc(r.home)}</td><td>${esc(r.lanes)}</td><td>${esc(r.runs)}</td></tr>`,
        )
        .join('')}</table>`
    : '<p class="muted">no claude session</p>';
};

const drawSide = () => {
  const h = state.history;
  if (!h) return;
  const m = h.mergeSlot;
  $('merge').innerHTML =
    m.state === 'unknown'
      ? '<p class="muted">unknown (no merge-slot.json)</p>'
      : m.state === 'free'
        ? `<p>free${m.queue.length ? `, queue: ${esc(formatQueue(m.queue))}` : ''}</p>`
        : `<p><b>${esc(m.holder)}</b>${m.pr ? ` · PR #${esc(m.pr)}` : ''}${m.branch ? ` · ${esc(m.branch)}` : ''}${m.since ? ` · held ${duration((h.now - m.since) / 1000)}` : ''}</p><p class="muted">queue: ${m.queue.length ? esc(formatQueue(m.queue)) : 'empty'}</p>`;
  $('gate').innerHTML = h.gate.length
    ? `<table><tr><th>started</th><th>lane</th><th>tasks</th><th>wall</th><th>parallel</th><th>tail</th></tr>${h.gate
        .map(
          (g) =>
            `<tr><td>${clock(g.start).slice(0, 5)}</td><td>${esc(laneName(g.lane))}</td><td>${g.tasks}${g.failed ? ` <span class="over-by">${g.failed} failed</span>` : ''}</td><td>${duration(g.wall / 1000)}</td><td>${g.parallelism.toFixed(1)}</td><td>${g.tailMs >= 1000 ? `${duration(g.tailMs / 1000)} alone: ${esc(g.tailTasks[0] ?? '')}` : '-'}</td></tr>`,
        )
        .join('')}</table>`
    : '<p class="muted">none in the history</p>';
};

const draw = () => {
  if (!lastSample()) return;
  drawTop();
  drawTimeline();
  drawCharts();
  drawReadout();
  drawDrill();
  drawSlots();
  drawProcs();
  drawSessions();
  drawSide();
};

const refresh = async () => {
  try {
    const res = await fetch(`/api/history?minutes=${state.windowMin}`);
    state.history = await res.json();
    state.samples = state.history.samples;
    syncWindow();
    draw();
  } catch {
    $('conn').textContent = 'server not reachable';
    $('conn').classList.remove('live');
  }
};

await refresh();
setInterval(refresh, 10_000);
window.addEventListener('resize', () => draw());
const stream = new EventSource('/api/stream');
stream.onopen = () => {
  $('conn').textContent = 'live';
  $('conn').classList.add('live');
};
stream.onerror = () => {
  $('conn').textContent = 'reconnecting';
  $('conn').classList.remove('live');
};
stream.onmessage = (e) => {
  const s = JSON.parse(e.data);
  state.samples.push(s);
  const cut = s.at - 4 * 3600_000;
  while (state.samples.length && state.samples[0].at < cut) state.samples.shift();
  draw();
};
