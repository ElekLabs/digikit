// Titles and names of the running `claude` sessions. A session's id is in `~/.claude/sessions/<pid>.json`; its transcript is
// `~/.claude/projects/<project>/<id>.jsonl`. Only two values are taken from a transcript, the last `"aiTitle":"..."` and the
// last `This session is <name>`; nothing else of it is kept or shown. Results are cached per pid. The reads come through
// `io` so tests pass fake text.
export const TITLE_TTL_MS = 60_000;
export const TAIL_BYTES = 1 << 20;
export const HEAD_BYTES = 256 << 10;

const TITLE = /"aiTitle":"((?:[^"\\]|\\.)*)"/g;
const NAME = /This session is ([A-Za-z0-9][A-Za-z0-9_.-]*)/g;

const last = (text, re) => {
  let hit;
  for (const m of text.matchAll(re)) hit = m;
  return hit;
};

// The last aiTitle of `text`, or undefined.
export const extractTitle = (text) => {
  const m = last(text, TITLE);
  if (!m) return undefined;
  try {
    return JSON.parse(`"${m[1]}"`);
  } catch {
    return m[1];
  }
};

// The last session name of `text`, or undefined.
export const extractName = (text) => last(text, NAME)?.[1].replace(/\.+$/, '');

// io: { sessionId(pid) -> string | undefined, tail(id, bytes) -> text | undefined, head(id, bytes) -> text | undefined }.
export class SessionTitles {
  #cache = new Map(); // pid -> { at, id, title, name }
  #io;
  #ttl;

  constructor(io, ttl = TITLE_TTL_MS) {
    this.#io = io;
    this.#ttl = ttl;
  }

  // { [pid]: { title?, name? } } for these pids; each is read at most once per ttl, dead pids are forgotten.
  get(pids, now) {
    const out = {};
    for (const pid of pids) {
      let hit = this.#cache.get(pid);
      if (!hit || now - hit.at >= this.#ttl) {
        hit = { at: now, ...this.#read(pid) };
        this.#cache.set(pid, hit);
      }
      out[pid] = { title: hit.title, name: hit.name };
    }
    for (const pid of this.#cache.keys()) if (!pids.includes(pid)) this.#cache.delete(pid);
    return out;
  }

  #read(pid) {
    const id = this.#io.sessionId(pid);
    if (!id) return {};
    const tail = this.#io.tail(id, TAIL_BYTES) ?? '';
    // The name is stated near the start of a session: look at the start when the tail does not have it.
    const name = extractName(tail) ?? extractName(this.#io.head(id, HEAD_BYTES) ?? '');
    return { title: extractTitle(tail), name };
  }
}
