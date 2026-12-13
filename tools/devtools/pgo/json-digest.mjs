// The text a digest is taken over. The stored profiles were keyed over the JSON text of Python's `json.dumps` (`, ` and `: ` separators, optional
// sorted keys, every non-ASCII character escaped); keeping the text keeps their keys.
import { createHash } from 'node:crypto';

const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** @returns {string} `json.dumps(value, sort_keys=sortKeys)` of Python */
export const pythonJson = (value, sortKeys = false) => {
  const text = (v) =>
    Array.isArray(v)
      ? `[${v.map(text).join(', ')}]`
      : v && typeof v === 'object'
        ? `{${(sortKeys ? Object.keys(v).sort(cmp) : Object.keys(v)).map((k) => `${text(k)}: ${text(v[k])}`).join(', ')}}`
        : JSON.stringify(v);
  return text(value).replace(/[^\x20-\x7e]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`);
};

/** @returns {string} the sha256 hex of a text */
export const sha256Text = (text) => createHash('sha256').update(text).digest('hex');
