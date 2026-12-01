// The dashboard page: draws /api/history and the /api/stream samples. No build step, no dependencies.
import { KINDS, duration, packRows, slotProgress, stackSeries, ticks, timeScale, visibleLanes } from './layout.js';

const $ = (id) => document.getElementById(id);
const esc = (s) =>
  String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const laneName = (lane) => (lane ? lane.split('/').pop() : '?');
const otherTop = () => (lastSample()?.otherTop ?? []).map((t) => `${t.name} ${t.cores.toFixed(1)}`).join(', ');
const cpuName = (lane) => (lane ? laneName(lane) : `other${otherTop() ? ` (${otherTop()})` : ''}`);
const kindsText = (kinds = {}) =>
  Object.entries(kinds)
    .filter(([, k]) => k.cpu >= 1)
    .sort((a, b) => b[1].cpu - a[1].cpu)
    .map(([name, k]) => `${name} ${(k.cpu / 100).toFixed(1)}${k.n > 1 ? ` (x${k.n})` : ''}`)
    .join(', ');
const clock = (ms) => new Date(ms).toTimeString().slice(0, 8);
const palette = [
  '#3a6fb0',
  '#c4571a',
  '#2a9d8f',
  '#7b5ea7',
  '#e0a526',
  '#b5446e',
  '#5c8a3a',
  '#8a5a3c',
  '#3a8fb0',
  '#a0a030',
];

const state = { history: undefined, samples: [], windowMin: 30 };
try {
  state.windowMin = Number(localStorage.getItem('window')) || 30;
} catch {
  // storage is a convenience
}
$('window').value = String(state.windowMin);
$('window').onchange = () => {
  state.windowMin = Number($('window').value);
  try {
    localStorage.setItem('window', String(state.windowMin));
  } catch {
    // storage is a convenience
  }
  refresh();
};

$('legend').innerHTML = KINDS.map(([k, label]) => `<span><i style="background:var(--k-${k})"></i>${label}</span>`).join(
  '',
);

const tip = $('tip');
const showTip = (event, text) => {
  tip.textContent = text;
  tip.hidden = false;
  tip.style.left = `${Math.min(event.clientX + 12, window.innerWidth - tip.offsetWidth - 8)}px`;
  tip.style.top = `${event.clientY + 14}px`;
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
const width = (el) => Math.max(480, el.clientWidth || 900);

// ---- header, why, alerts
const drawTop = () => {
  const s = lastSample();
  if (!s) return;
  $('clock').textContent = clock(s.at);
  $('machine').textContent =
    `${s.cores} cores, busy ${s.busy}%, load ${s.load.toFixed(1)}, ${s.idle.toFixed(1)} idle, emulators ${s.emu.budgeted}/${s.emu.budget} budgeted`;
  $('why').textContent = `why idle: ${s.why}`;
  $('alerts').innerHTML = s.alerts.length
    ? s.alerts.map((a) => `<div class="alert ${a.level}">${esc(a.text)}</div>`).join('')
    : '<div class="alert none">no alerts</div>';
};

// ---- timeline
const drawTimeline = () => {
  const h = state.history;
  const s = lastSample();
  if (!h || !s) return;
  const now = s.at;
  const from = now - state.windowMin * 60_000;
  const W = width($('timeline'));
  const left = 190;
  const x = timeScale(from, now, left, W - left - 12);
  const tasks = h.tasks.filter((t) => (t.end ?? now) >= from);
  const runs = h.runs.filter((r) => (r.end ?? now) >= from);
  const lanes = visibleLanes(h.lanes, tasks, runs);
  const ROW = 14;
  let y = 22;
  const parts = [];
  const step = state.windowMin <= 30 ? 5 : 10;
  const axis = ticks(from, now, step);
  const body = [];
  for (const lane of lanes) {
    const mine = tasks.filter((t) => (t.lane ?? '') === lane.lane);
    const packed = packRows(mine, now);
    for (const r of runs.filter((r) => (r.lane ?? '') === lane.lane)) {
      const x0 = x(r.start);
      const x1 = Math.max(x0 + 2, x(r.end ?? now));
      const done = r.tasks ? r.tasks.ok + r.tasks.fail : 0;
      body.push(
        `<rect data-tip="${esc(`run: ${r.command}\n${done} tasks finished in its log\n${r.end ? 'ended' : 'running'}, started ${clock(r.start)}`)}" x="${x0}" y="${y + 1}" width="${x1 - x0}" height="4" rx="2" fill="var(--muted)" fill-opacity="0.6"/>`,
      );
    }
    const labelRows = Math.min(lane.sessions.length, 3) + (lane.sessions.length > 3 ? 1 : 0);
    const height = Math.max(packed.rows * ROW + 12, 30 + labelRows * 12);
    body.push(`<line class="axis" x1="0" x2="${W}" y1="${y + height}" y2="${y + height}"/>`);
    const label = [`<text x="8" y="${y + 14}" font-weight="600">${esc(lane.name)}</text>`];
    lane.sessions
      .slice(0, 3)
      .forEach((c, i) =>
        label.push(`<text class="muted-text" x="8" y="${y + 28 + i * 12}">claude ${c.pid}, ${duration(c.ageS)}</text>`),
      );
    if (lane.sessions.length > 3)
      label.push(`<text class="muted-text" x="8" y="${y + 64}">+${lane.sessions.length - 3} more</text>`);
    body.push(label.join(''));
    for (const t of packed.tasks) {
      const x0 = x(t.start);
      const x1 = Math.max(x0 + 2, x(t.end ?? now));
      const ty = y + 6 + t.row * ROW;
      const wait = t.waitMs ? Math.min(x1 - x0, x(t.start + t.waitMs) - x0) : 0;
      const dur = ((t.end ?? now) - t.start) / 1000;
      const tipText = `${t.id}\n${laneName(t.lane)}\n${t.state}${t.waitMs ? `, slot wait ${duration(t.waitMs / 1000)}` : ''}\n${duration(dur)}  ${clock(t.start)}`;
      body.push(
        `<g data-tip="${esc(tipText)}"><rect x="${x0}" y="${ty}" width="${x1 - x0}" height="${ROW - 3}" rx="2" fill="var(--k-${t.kind})"${t.state === 'running' ? ' fill-opacity="0.75"' : ''}/>` +
          (wait > 0
            ? `<rect x="${x0}" y="${ty}" width="${wait}" height="${ROW - 3}" rx="2" fill="url(#hatch)"/>`
            : '') +
          (t.state === 'failed'
            ? `<rect x="${x0}" y="${ty}" width="${x1 - x0}" height="${ROW - 3}" rx="2" fill="none" stroke="var(--bad)" stroke-width="2"/>`
            : '') +
          `</g>`,
      );
    }
    y += height;
  }
  for (const t of axis) {
    parts.push(
      `<line class="axis" x1="${x(t)}" x2="${x(t)}" y1="16" y2="${y}"/><text class="muted-text" x="${x(t)}" y="11" text-anchor="middle">${clock(t).slice(0, 5)}</text>`,
    );
  }
  const defs = `<defs><pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="var(--panel)" fill-opacity="0.55"/><line x1="0" y1="0" x2="0" y2="6" stroke="var(--wait)" stroke-width="2.5"/></pattern></defs>`;
  $('timeline').innerHTML = lanes.length
    ? `<svg viewBox="0 0 ${W} ${y + 4}" height="${y + 4}">${defs}${parts.join('')}${body.join('')}<line x1="${x(now)}" x2="${x(now)}" y1="16" y2="${y}" stroke="var(--bad)" stroke-width="1"/></svg>`
    : '<p class="muted" style="padding:8px">no tasks in this window</p>';
};

// ---- CPU strip and emulator cores
const lineChart = (el, samples, now, from, { max, series, layers = [] }) => {
  const W = width(el);
  const H = el.classList.contains('short') ? 110 : 190;
  const left = 36;
  const x = timeScale(from, now, left, W - left - 150);
  const y = (v) => H - 18 - (Math.min(v, max) / max) * (H - 30);
  const out = [];
  for (let v = 0; v <= max; v += max > 8 ? 4 : 2)
    out.push(
      `<line class="axis" x1="${left}" x2="${W - 150}" y1="${y(v)}" y2="${y(v)}"/><text class="muted-text" x="${left - 4}" y="${y(v) + 4}" text-anchor="end">${v}</text>`,
    );
  for (const t of ticks(from, now, state.windowMin <= 30 ? 5 : 10))
    out.push(`<text class="muted-text" x="${x(t)}" y="${H - 4}" text-anchor="middle">${clock(t).slice(0, 5)}</text>`);
  layers.forEach((l, i) => {
    const top = l.points.map((p) => `${x(p.x)},${y(p.y1)}`);
    const bottom = l.points.map((p) => `${x(p.x)},${y(p.y0)}`).reverse();
    out.push(
      `<polygon points="${top.concat(bottom).join(' ')}" fill="${l.color}" fill-opacity="0.8" data-tip="${esc(cpuName(l.lane))}"/>`,
    );
  });
  let ly = 14;
  for (const s of series) {
    const pts = samples.map((p) => `${x(p.at)},${y(s.value(p))}`).join(' ');
    out.push(
      `<polyline points="${pts}" fill="none" stroke="${s.color}" stroke-width="${s.width ?? 1.5}"${s.dash ? ` stroke-dasharray="${s.dash}"` : ''}/>`,
    );
    out.push(`<text x="${W - 144}" y="${ly}" fill="${s.color}" style="fill:${s.color}">${esc(s.label)}</text>`);
    ly += 14;
  }
  layers.slice(0, 7).forEach((l) => {
    out.push(
      `<rect x="${W - 144}" y="${ly - 8}" width="9" height="9" fill="${l.color}"/><text x="${W - 130}" y="${ly}">${esc(cpuName(l.lane).slice(0, 24))}</text>`,
    );
    ly += 13;
  });
  el.innerHTML = `<svg viewBox="0 0 ${W} ${H}" height="${H}">${out.join('')}</svg>`;
};

const drawCpu = () => {
  const s = lastSample();
  if (!s) return;
  const now = s.at;
  const from = now - state.windowMin * 60_000;
  const samples = state.samples.filter((p) => p.at >= from);
  if (samples.length < 2) return;
  const layers = stackSeries(samples).map((l, i) => ({
    ...l,
    color: l.lane === '' ? 'var(--k-other)' : palette[i % palette.length],
  }));
  lineChart($('cpu'), samples, now, from, {
    max: s.cores,
    layers,
    series: [
      { label: `total ${s.cores}`, color: 'var(--text)', value: (p) => p.cores },
      { label: `work budget ${s.emu.budget}`, color: 'var(--ok)', value: (p) => p.emu.budget, dash: '6 3' },
      { label: `keep ${s.reserve} free`, color: 'var(--warn)', value: (p) => p.cores - p.reserve, dash: '2 3' },
    ],
  });
  lineChart($('emu'), samples, now, from, {
    max: Math.max(s.emu.budget, 4),
    series: [
      { label: 'budgeted', color: 'var(--k-python)', value: (p) => p.emu.budgeted, width: 2 },
      { label: 'actual', color: 'var(--k-coupled)', value: (p) => p.emu.actual, width: 2 },
      { label: `budget ${s.emu.budget}`, color: 'var(--ok)', value: (p) => p.emu.budget, dash: '6 3', width: 1 },
    ],
  });
};

// ---- slots and waiters
const drawSlots = () => {
  const s = lastSample();
  if (!s) return;
  $('slots').innerHTML = s.slots.length
    ? s.slots
        .map((c) => {
          const p = slotProgress(c);
          const over = c.over;
          return `<div class="cell${over ? ' over' : ''}"><b>${esc(c.target ?? `pid ${c.pid}`)}</b>
            <div class="sub">${esc(laneName(c.lane))} &middot; ${esc(c.mode)} &middot; budget ${c.cores} cores, actual ${(c.cpu / 100).toFixed(1)}</div>
            <div class="sub">${esc(kindsText(c.kinds))}</div>
            <div class="sub">${duration(c.ageS)}${c.lastPassS ? ` of ${duration(c.lastPassS)} last pass` : ' (no earlier pass)'}${over ? ` <span class="over-by">over by ${duration(c.overByS)}</span>` : ''}</div>
            <div class="bar"><i style="width:${Math.round(p.fraction * 100)}%"></i></div></div>`;
        })
        .join('')
    : '<p class="muted">no emulator holds a slot</p>';
  $('waiting').innerHTML = s.waiting.length
    ? `<table><tr><th>lane</th><th>target</th><th>mode</th><th>waited</th><th>reason</th></tr>${s.waiting
        .map(
          (w) =>
            `<tr><td>${esc(laneName(w.lane))}</td><td>${esc(w.target ?? '?')}</td><td>${esc(w.mode)}</td><td>${duration(w.waitedS)}</td><td>${esc(w.reason ?? '-')}</td></tr>`,
        )
        .join('')}</table>`
    : '<p class="muted">nobody waits</p>';
};

// ---- merge slot and gate runs
const drawSide = () => {
  const h = state.history;
  if (!h) return;
  const m = h.mergeSlot;
  $('merge').innerHTML =
    m.state === 'unknown'
      ? '<p class="muted">unknown (no merge-slot.json)</p>'
      : m.state === 'free'
        ? `<p>free${m.queue.length ? `, queue: ${esc(m.queue.join(', '))}` : ''}</p>`
        : `<p><b>${esc(m.holder)}</b>${m.pr ? ` &middot; PR #${esc(m.pr)}` : ''}${m.branch ? ` &middot; ${esc(m.branch)}` : ''}${m.since ? ` &middot; held ${duration((h.now - m.since) / 1000)}` : ''}</p><p class="muted">queue: ${m.queue.length ? esc(m.queue.join(', ')) : 'empty'}</p>`;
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
  drawTop();
  drawTimeline();
  drawCpu();
  drawSlots();
  drawSide();
};

const refresh = async () => {
  try {
    const res = await fetch(`/api/history?minutes=${state.windowMin}`);
    state.history = await res.json();
    state.samples = state.history.samples;
    draw();
  } catch {
    $('conn').textContent = 'server not reachable';
    $('conn').classList.remove('live');
  }
};

await refresh();
setInterval(refresh, 10_000);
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
  const cut = s.at - 60 * 60_000;
  while (state.samples.length && state.samples[0].at < cut) state.samples.shift();
  draw();
};
