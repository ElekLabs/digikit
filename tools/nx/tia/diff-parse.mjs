// The changes between two commits, from `git diff -M -U0` text: one entry per file with its status and the old-side line ranges that changed.
// `{ path, oldPath, status: 'A'|'M'|'D'|'R', hunks: [{ start, count }] | undefined }`. `hunks` are lines of the OLD file (what a coverage map
// recorded); an insertion is the range of the line it follows. Undefined for a file with no text diff (binary, mode only, pure rename).

/** @returns {{ path: string, oldPath: string, status: string, hunks?: { start: number, count: number }[] }[]} */
export const parseDiff = (text) => {
  const files = [];
  /** @type {{ path: string, oldPath: string, status: string, hunks?: { start: number, count: number }[] } | null} */
  let cur = null;
  const strip = (p) => (p === '/dev/null' ? undefined : p.replace(/^[ab]\//, '').replace(/\t.*$/, ''));
  for (const line of text.split('\n')) {
    if (line.startsWith('diff --git ')) {
      const rest = line.slice('diff --git '.length);
      const cut = rest.indexOf(' b/');
      cur = { path: rest.slice(cut + 3), oldPath: rest.slice(2, cut), status: 'M' };
      files.push(cur);
    } else if (cur === null) continue;
    else if (line.startsWith('new file mode')) cur.status = 'A';
    else if (line.startsWith('deleted file mode')) cur.status = 'D';
    else if (line.startsWith('rename from ')) {
      cur.oldPath = line.slice('rename from '.length);
      cur.status = 'R';
    } else if (line.startsWith('rename to ')) cur.path = line.slice('rename to '.length);
    else if (line.startsWith('--- ')) cur.oldPath = strip(line.slice(4)) ?? cur.oldPath;
    else if (line.startsWith('+++ ')) cur.path = strip(line.slice(4)) ?? cur.path;
    else if (line.startsWith('@@ ')) {
      const m = /^@@ -(\d+)(?:,(\d+))? /.exec(line);
      if (m) {
        const count = m[2] ? Number(m[2]) : 1;
        (cur.hunks ??= []).push({ start: Number(m[1]), count });
      }
    }
  }
  return files;
};

/** The lines of `lines` (old-file line numbers) that a change touches; an insertion after line n touches n and n + 1. */
export const hitLines = (lines, hunks) =>
  lines.filter((l) =>
    hunks.some((h) => (h.count === 0 ? l === h.start || l === h.start + 1 : l >= h.start && l < h.start + h.count)),
  );
