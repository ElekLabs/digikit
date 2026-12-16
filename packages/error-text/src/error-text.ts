const MAX = 200;

/** Readable text of a caught value of any type; never "[object Object]", and never throws (it runs inside catch blocks). */
export function errorText(e: unknown): string {
  try {
    return describe(e);
  } catch {
    // a throwing getter or a revoked proxy: the value cannot be read at all
    return 'an unreadable error value';
  }
}

function describe(e: unknown): string {
  if (e instanceof Error) return e.message;
  if (typeof e === 'string') return e;
  if (e === null) return 'null';
  if (e === undefined) return 'undefined';
  if (typeof e === 'number' || typeof e === 'boolean' || typeof e === 'bigint') return String(e);
  if (typeof e === 'symbol') return e.toString();
  if (typeof e !== 'object') return typeof e;
  const message = (e as { message?: unknown }).message;
  if (typeof message === 'string') return message;
  try {
    const json = JSON.stringify(e);
    if (typeof json !== 'string') return constructorName(e);
    return json.length > MAX ? `${json.slice(0, MAX)}…` : json;
  } catch {
    return constructorName(e);
  }
}

function constructorName(e: object): string {
  const name = (e as { constructor?: { name?: unknown } }).constructor?.name;
  return typeof name === 'string' && name ? name : 'Object';
}
