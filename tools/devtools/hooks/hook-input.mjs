// The JSON event that Claude Code writes to a hook's stdin, read as Python's `json.load(sys.stdin)` reads it: strict UTF-8, a byte
// order mark is an error, and NaN and Infinity are numbers.

const CONSTANT = /("(?:[^"\\]|\\[\s\S])*")|(?<=(?:^|[[,:])[ \t\n\r]*)(-?Infinity|NaN)(?=[ \t\n\r]*(?:[,\]}]|$))/g;

/** The event in `bytes`; throws when they are not UTF-8 JSON. */
export function parseHookInput(bytes) {
  const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
  try {
    return JSON.parse(text);
  } catch (error) {
    // a number too large for a double: not finite and truthy, like Python's nan and inf
    const numbers = text.replace(CONSTANT, (all, string) => string ?? '1e999');
    if (numbers === text) throw error;
    return JSON.parse(numbers);
  }
}

export const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value);
/** `dict.get`: an own key only. */
export const get = (object, key, absent) => (Object.hasOwn(object, key) ? object[key] : absent);

export async function readStdin() {
  const chunks = [];
  for await (const chunk of process.stdin) chunks.push(chunk);
  return Buffer.concat(chunks);
}
