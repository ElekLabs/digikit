// The merge slot queue as text. An entry is the writer's object { by, pr, branch, paused }, a plain string or a number
// (a PR). Pure (no DOM); tests run it under node.
export const formatQueueEntry = (entry) => {
  if (entry === null || entry === undefined) return '?';
  if (typeof entry === 'number') return `#${entry}`;
  if (typeof entry !== 'object') return String(entry);
  const what = entry.pr ? `#${entry.pr}` : entry.branch ? String(entry.branch) : undefined;
  const text = what ? (entry.by ? `${what} (${entry.by})` : what) : entry.by ? String(entry.by) : '?';
  return entry.paused ? `${text} paused` : text;
};

export const formatQueue = (queue) => (queue ?? []).map(formatQueueEntry).join(', ');
