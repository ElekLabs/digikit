// The text a digest is taken over. The stored profiles and the build stores (tools/nx/emud-key.mjs) were keyed over the JSON text of Python's
// `json.dumps`: `, ` and `: ` separators (or none with `compact`), optional sorted keys, every non-ASCII character escaped. Keeping the text keeps
// their keys. One owner of that text and of the sha256 of a text.
import { createHash } from 'node:crypto';

const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** @returns {string} `json.dumps(value, sort_keys=sortKeys[, separators=(',', ':')])` of Python */
export const pythonJson = (value, { sortKeys = false, compact = false } = {}) => {
  const item = compact ? ',' : ', ';
  const colon = compact ? ':' : ': ';
  const text = (v) =>
    Array.isArray(v)
      ? `[${v.map(text).join(item)}]`
      : v && typeof v === 'object'
        ? `{${(sortKeys ? Object.keys(v).toSorted(cmp) : Object.keys(v)).map((k) => `${text(k)}${colon}${text(v[k])}`).join(item)}}`
        : JSON.stringify(v);
  return text(value).replace(/[^\x20-\x7e]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`);
};

/** @returns {string} the sha256 hex of a text */
export const sha256Text = (text) => createHash('sha256').update(text).digest('hex');
