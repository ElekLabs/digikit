// The audit as Markdown and as an HTML page that sits beside the genhtml report.
import type { Audit } from './audit.ts';

const NOTE =
  'Coverage is a candidate signal, not proof: a line a test does not reach may still be asserted through state, and a shared line may be asserted differently. Read each flagged test before merging, moving or dropping it.';

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

export function auditMarkdown(a: Audit, top = 30): string {
  const out = ['## Audit', '', NOTE, ''];
  out.push(
    `Baseline (lines every case of a device ran${a.options.baselineFiles ? `, plus the cases of ${a.options.baselineFiles}` : ''}): ${Object.entries(
      a.baseline,
    )
      .map(([d, n]) => `${d} ${n}`)
      .join(
        ', ',
      )} lines. Unique: lines beyond the baseline that no other test of the device ran; merge or drop at ${a.options.minUnique} or fewer.`,
    '',
    '| device | file | test | lines | beyond baseline | unique | lower level too | flags |',
    '| --- | --- | --- | ---: | ---: | ---: | ---: | --- |',
  );
  for (const t of a.tests.slice(0, top))
    out.push(
      `| ${t.device} | ${t.file} | ${t.test} | ${t.lines} | ${t.beyondBaseline} | ${t.unique} | ${t.lowerCovered} | ${t.flags.join(', ')} |`,
    );
  if (a.tests.length > top) out.push('', `${a.tests.length - top} more tests in the JSON.`);
  out.push(
    '',
    '### Lines both a device test and a lower level cover',
    '',
    '| file | device lines | both |',
    '| --- | ---: | --- |',
  );
  for (const o of a.overlap.slice(0, top))
    out.push(
      `| ${o.file} | ${o.device} | ${Object.entries(o.both)
        .map(([l, n]) => `${l} ${n}`)
        .join(', ')} |`,
    );
  return `${out.join('\n')}\n`;
}

export function auditHtml(a: Audit): string {
  const rows = a.tests
    .map(
      (t) =>
        `<tr class="${t.flags.join(' ')}"><td>${esc(t.device)}</td><td>${esc(t.file)}</td><td>${esc(t.test)}</td><td>${t.lines}</td><td>${t.beyondBaseline}</td><td>${t.unique}</td><td>${t.lowerCovered}</td><td>${t.flags.join(', ')}</td></tr>`,
    )
    .join('\n');
  const overlap = a.overlap
    .map(
      (o) =>
        `<tr><td>${esc(o.file)}</td><td>${o.device}</td><td>${Object.entries(o.both)
          .map(([l, n]) => `${esc(l)} ${n}`)
          .join(', ')}</td></tr>`,
    )
    .join('\n');
  return `<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Test audit</title>
<style>body{font:14px system-ui,sans-serif;margin:2em}table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:2px 8px}td:nth-child(n+4){text-align:right}tr.merge-or-drop{background:#fff4d6}tr.move-down{background:#e3f0ff}</style></head><body>
<p><a href="index.html">coverage report</a></p>
<h1>Test audit</h1>
<p>${esc(NOTE)}</p>
<p>Baseline: ${Object.entries(a.baseline)
    .map(([d, n]) => `${esc(d)} ${n} lines`)
    .join(
      ', ',
    )}. Unique: lines beyond the baseline that no other test of the device ran; merge or drop at ${a.options.minUnique} or fewer.</p>
<table><tr><th>device</th><th>file</th><th>test</th><th>lines</th><th>beyond baseline</th><th>unique</th><th>lower level too</th><th>flags</th></tr>
${rows}
</table>
<h2>Lines both a device test and a lower level cover</h2>
<table><tr><th>file</th><th>device lines</th><th>both</th></tr>
${overlap}
</table></body></html>
`;
}
