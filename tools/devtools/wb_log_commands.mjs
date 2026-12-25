// The log commands of wb (tools/devtools/wb.mjs): the runtime's log over the same SysEx session as the rest of wb (packages/dk-session).
// `mise run dk:log` runs `wb log`.
//
//     wb (--port SUB | --emu [--run-dir DIR]) log follow [--out FILE] [--interval S] [--once] [--from SEQ] [--level L] [--module NAME]
//     wb (--port SUB | --emu [--run-dir DIR]) log crash [--image X.syx [--module M.dkm]...]
//     wb (--port SUB | --emu [--run-dir DIR]) log level [LEVEL] [--module NAME=LEVEL|NAME=default]...
//     wb (--port SUB | --emu [--run-dir DIR]) log peek ADDR LEN
//     wb (--port SUB | --emu [--run-dir DIR]) log card [on|off|get [--out DIR]]
//
// Every command needs a target on the command line (wb_target.mjs). `follow` writes each event to the terminal and to a file (default
// out/runs/device-logs/<date>.log, appended); Ctrl-C ends it. It stops when the device restarts or stops answering. `follow` and `crash` print
// the log themselves, so they have no log check; the other commands do. docs/DEVELOPMENT.md "The runtime's log from the command line".
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import {
  USE_DEFAULT,
  LogCursor,
  changeLevel,
  eventLine,
  hasCap,
  moduleNames,
  runtimeEvent,
} from '../../packages/dk-session/src/index.ts';
import { LOG_LEVELS } from '../../packages/dk-session/src/gen_proto.ts';
import { errorText } from '../../packages/error-text/src/index.ts';
import { crash } from './wb_log_crash.mjs';
import { NO_DEBUG_MODULE, follow, moduleRecord } from './wb_log_follow.mjs';
import { namesFor } from './wb_log_names.mjs';
import { targetError } from './wb_target.mjs';

/** The words after each command: the fewest and the most. */
const ARGS = { follow: [0, 0], crash: [0, 0], level: [0, 1], peek: [2, 2], card: [0, 1] };

const USAGE =
  'usage: wb (--port SUB | --emu [--run-dir DIR]) log follow [--out FILE] [--interval S] [--once] [--from SEQ] [--level L] [--module NAME] | crash [--image X.syx [--module M.dkm]...] | level [LEVEL] [--module NAME=LEVEL]... | peek ADDR LEN | card [on|off|get [--out DIR]]';

/** A level by name or number 0 to 4. */
export function levelOf(text) {
  const t = String(text).toLowerCase();
  if (LOG_LEVELS.includes(t)) return LOG_LEVELS.indexOf(t);
  if (/^\d+$/.test(t) && Number(t) < LOG_LEVELS.length) return Number(t);
  throw new Error(`unknown level "${text}" (one of ${LOG_LEVELS.join(', ')} or 0 to ${LOG_LEVELS.length - 1})`);
}

/** `NAME=LEVEL` or `NAME=default` of `level --module`. */
function moduleLevel(item) {
  const cut = item.indexOf('=');
  const [name, value] = [item.slice(0, cut), item.slice(cut + 1)];
  if (cut < 1 || !value) throw new Error(`--module ${item}: expected NAME=LEVEL`);
  return { name, level: value === 'default' ? USE_DEFAULT : levelOf(value) };
}

function count(text, what) {
  const n = String(text).trim() === '' ? NaN : Number(text);
  if (!Number.isInteger(n) || n < 0) throw new Error(`${what}: not a number: "${text}"`);
  return n;
}

/** The file `follow` appends to without `--out`: one a day. */
export function defaultLogFile(root) {
  const today = new Date();
  const two = (n) => String(n).padStart(2, '0');
  const date = `${today.getFullYear()}-${two(today.getMonth() + 1)}-${two(today.getDate())}`;
  return path.join(root, 'out/runs/device-logs', `${date}.log`);
}

/** The options of one command, read and checked before the target is opened. */
function parse(sub, rest, opts, root) {
  const modules = opts.module ?? [];
  if (sub === 'follow') {
    if (modules.length > 1) throw new Error('follow takes one --module');
    const seconds = opts.interval === undefined ? 1 : Number(opts.interval);
    if (!(seconds >= 0)) throw new Error(`--interval: not a number of seconds: "${opts.interval}"`);
    return {
      out: opts.out ?? defaultLogFile(root),
      intervalMs: seconds * 1000,
      once: !!opts.once,
      from: opts.from === undefined ? 0 : count(opts.from, '--from'),
      level: opts.level === undefined ? undefined : levelOf(opts.level),
      module: modules[0],
    };
  }
  if (sub === 'level') {
    return { level: rest[0] === undefined ? undefined : levelOf(rest[0]), modules: modules.map(moduleLevel) };
  }
  if (sub === 'peek') return { addr: count(rest[0], 'ADDR'), length: count(rest[1], 'LEN') };
  if (sub === 'card' && !['on', 'off', 'get', undefined].includes(rest[0])) throw new Error(USAGE);
  return {};
}

export function hexDump(addr, data) {
  const lines = [];
  for (let i = 0; i < data.length; i += 16) {
    const chunk = Array.from(data.subarray(i, i + 16));
    const hex = chunk.map((b) => b.toString(16).padStart(2, '0')).join(' ');
    const ascii = chunk.map((b) => (b >= 32 && b < 127 ? String.fromCharCode(b) : '.')).join('');
    lines.push(`${(addr + i).toString(16).padStart(8, '0')}  ${hex.padEnd(47)}  ${ascii}`);
  }
  return lines.join('\n');
}

/** `log level`: set the default level and module levels in one request, then show what the runtime has. */
async function levels(session, { level, modules }, { log }) {
  const info = await session.info();
  if (!hasCap(info, 'LOGCFG')) throw new Error('the debug module (digikit/debug) is not loaded');
  const names = new Map((await session.modules()).map((m) => [m.index + 1, m.name]));
  const changes = level === undefined ? [] : [{ what: 'default', level }];
  if (modules.length) {
    // the names the log shows are those of its MOD_LIST events
    const cursor = new LogCursor(session);
    cursor.fromBoot();
    const logged = hasCap(info, 'LOG') ? moduleNames((await cursor.read()).events) : new Map();
    for (const m of modules)
      changes.push({ what: 'module', index: moduleRecord(m.name, logged, names), level: m.level });
  }
  if (changes.length) await changeLevel(session, ...changes);
  const config = await session.logConfig();
  const text = (v) => (v === USE_DEFAULT ? 'default' : (LOG_LEVELS[v] ?? String(v)));
  log(`default: ${text(config.level)}`);
  log(`debug module: ${config.debug ? 'loaded' : 'not loaded'}`);
  config.modules.forEach((v, i) => {
    if (v !== USE_DEFAULT) log(`module ${i} (${names.get(i + 1) ?? `mod#${i}`}): ${text(v)}`);
  });
}

async function peek(session, { addr, length }, { log }) {
  if (!hasCap(await session.info(), 'LOG')) throw new Error(NO_DEBUG_MODULE);
  log(hexDump(addr, await session.peek(addr, length)));
}

/** The card log state in one line. */
function cardText(s) {
  if (!s) return 'not supported (this debug module has no card log)';
  const since = s.msSinceWrite === null ? 'no write yet' : `last write ${(s.msSinceWrite / 1000).toFixed(1)} s ago`;
  return `${s.state} (switch ${s.on ? 'on' : 'off'}), file cardlog-${s.file}.bin, ${s.writes} writes, ${since}, last status ${s.lastStatus}`;
}

/** `log card get`: the card log files, raw and decoded, to --out (else a new folder in out/runs/cardlog), the older boot first. */
async function cardGet(session, { root, out, log }) {
  const files = await session.readCardLog();
  if (files.length === 0) return log('no card log file on the card');
  const now = new Date();
  const two = (n) => String(n).padStart(2, '0');
  const stamp = `${now.getFullYear()}${two(now.getMonth() + 1)}${two(now.getDate())}-${two(now.getHours())}${two(now.getMinutes())}${two(now.getSeconds())}`;
  const dir = path.resolve(out ?? path.join(root, 'out/runs/cardlog', stamp));
  mkdirSync(dir, { recursive: true });
  for (const f of files) {
    const name = `boot${f.bootSeq}-cardlog-${f.file}${f.kind === 'incident' ? '-inc' : ''}`;
    const lines = [
      `# file ${f.file} ${f.kind}, boot ${f.bootSeq}, write ${f.writeNo}, ${f.events.length} events, seq ${f.oldestSeq}..${f.newestSeq}`,
      ...f.events.map((e) => eventLine(runtimeEvent(e))),
    ];
    if (f.raw) writeFileSync(path.join(dir, `${name}.bin`), f.raw);
    writeFileSync(path.join(dir, `${name}.txt`), `${lines.join('\n')}\n`);
    log(path.join(dir, `${name}.bin`));
    log(path.join(dir, `${name}.txt`));
  }
}

/** A signal that Ctrl-C aborts, once: a second Ctrl-C ends the process. */
export function onInterrupt() {
  const control = new AbortController();
  const stop = () => control.abort();
  process.once('SIGINT', stop);
  return { signal: control.signal, dispose: () => process.off('SIGINT', stop) };
}

/**
 * One `wb log` command. `portGiven` says that `--port` was on the command line; `withSession` opens the target and runs its argument on the
 * session; `memory` gives the saved log position of the target. A command without one target, or with wrong words, fails before anything is
 * opened. `setStatus(1)` reports a failure; success reports nothing, so it cannot hide an error that the log check of wb found.
 */
export async function logCommand({
  sub,
  rest,
  opts,
  portGiven,
  root,
  withSession,
  memory,
  fail,
  setStatus,
  log = console.log,
  error = console.error,
  interrupt = onInterrupt,
}) {
  if (sub === 'info') fail('log info is gone: use `mise run dk:store -- (--port SUB | --emu) info`');
  if (!Object.hasOwn(ARGS, sub ?? '') || rest.length < ARGS[sub][0] || rest.length > ARGS[sub][1]) fail(USAGE);
  const refused = targetError('log commands', opts, portGiven);
  if (refused) fail(refused);
  let options;
  try {
    options = parse(sub, rest, opts, root);
  } catch (e) {
    fail(errorText(e));
  }
  const run = {
    async follow(session) {
      const stop = interrupt();
      try {
        const context = { memory: memory(), signal: stop.signal, emulated: !!opts.emu, setStatus, log, error };
        await follow(session, options, context);
      } finally {
        stop.dispose();
      }
    },
    async crash(session) {
      const note = (text) => error(text);
      const names = opts.image
        ? (s) => namesFor(s, { image: opts.image, modules: opts.module, root, fail, note })
        : undefined;
      await crash(session, { names }, { memory: memory(), log, error });
    },
    level: (session) => levels(session, options, { log }),
    peek: (session) => peek(session, options, { log }),
    async card(session) {
      const [what] = rest;
      if (what === 'get') await cardGet(session, { root, out: opts.out, log });
      else log(cardText(what === undefined ? await session.cardLog() : await session.setCardLog(what === 'on')));
    },
  };
  await withSession(async (session) => {
    try {
      await run[sub](session);
    } catch (e) {
      error(`error: ${errorText(e)}`);
      setStatus(1);
    }
  });
}
