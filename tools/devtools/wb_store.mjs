// The store commands of wb (tools/devtools/wb.mjs): the module store on the card over the same SysEx session as the rest of wb
// (packages/dk-session). `mise run dk:store` runs `wb store`.
//
//     wb (--port SUB | --emu [--run-dir DIR]) store info
//     wb (--port SUB | --emu [--run-dir DIR]) store ls [PREFIX]
//     wb (--port SUB | --emu [--run-dir DIR]) store modules
//     wb (--port SUB | --emu [--run-dir DIR]) store put FILE [PATH]     (PATH: default modules/<file name>; checked on the device after the upload)
//     wb (--port SUB | --emu [--run-dir DIR]) store rm PATH
//     wb (--port SUB | --emu [--run-dir DIR]) store clear
//     wb (--port SUB | --emu [--run-dir DIR]) store mkdir PATH
//     wb (--port SUB | --emu [--run-dir DIR]) store mv SRC DST
//
// Every command needs a target on the command line: the default MIDI port of wb is not taken here, so that `store clear` never empties
// a device nobody named. `info` prints every INFO field as `key: value` and one `capacity` line per pool; `ls` prints path, size and hash.
import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { fmtVersion, hasCap, limitKindName, storePath } from '../../packages/dk-session/src/index.ts';
import { CAP } from '../../packages/dk-session/src/gen_proto.ts';
import { poolByHash } from '../../packages/workbench-core/src/gen_resources.ts';
import { errorText } from '../../packages/error-text/src/index.ts';

/** The words of each command: the fewest and the most. */
const ARGS = {
  info: [0, 0],
  ls: [0, 1],
  modules: [0, 0],
  put: [1, 2],
  rm: [1, 1],
  clear: [0, 0],
  mkdir: [1, 1],
  mv: [2, 2],
};

const USAGE =
  'usage: wb (--port SUB | --emu [--run-dir DIR]) store info | ls [PREFIX] | modules | put FILE [PATH] | rm PATH | clear | mkdir PATH | mv SRC DST';

const hex = (n) => `0x${n.toString(16)}`;
const hash8 = (n) => `0x${n.toString(16).padStart(8, '0')}`;
const pyBool = (b) => (b ? 'True' : 'False');

/** The INFO capability word as the names of its features, in bit order; a bit this build does not know is `bitN`. */
function capNames(caps) {
  const names = Object.entries(CAP)
    .toSorted((a, b) => a[1] - b[1])
    .filter(([, bit]) => (caps >>> bit) & 1)
    .map(([name]) => name);
  const known = new Set(Object.values(CAP));
  for (let bit = 0; bit < 32; bit++) if ((caps >>> bit) & 1 && !known.has(bit)) names.push(`bit${bit}`);
  return names.join(' ');
}

/** The lines of `store info`: the fields of the reply, then the capacity of every pool (`pools` is null when the runtime reports none). */
export function infoLines(info, pools) {
  const fields = [
    ['protocol', info.protocol],
    ['runtime', `${fmtVersion(info.runtime)} (${info.runtime})`],
    ['caps', info.caps === null ? 'None' : capNames(info.caps)],
    ['image_id', info.image_id ?? 'None'],
    ['port', info.port],
    ['free_bytes', info.free_bytes],
    ['max_chunk', info.max_chunk],
    ['safe', pyBool(info.safe_mode)],
    ['upload_open', pyBool(info.upload_open)],
    ['card_read_only', pyBool(info.card_read_only)],
    ['debug_on', pyBool(info.log_sink)],
    ['crash_found', pyBool(info.fault_found)],
    ['log_oldest', info.log_oldest ?? 0],
    ['log_newest', info.log_newest ?? 0],
  ];
  const lines = fields.map(([key, value]) => `${key}: ${value}`);
  if (!pools) return [...lines, 'capacity: not reported by this runtime (needs 0.16.0)'];
  for (const p of pools) {
    const name = poolByHash(p.owner, p.name)?.id ?? `${hash8(p.owner)}.${hash8(p.name)}`;
    // the store is counted in KiB: it can be 22 GiB
    const unit = name === 'core.store' ? ' KiB' : '';
    const tail = p.largest ? `  largest free ${p.largest}` : '';
    lines.push(`capacity ${name}: ${p.used}/${p.limit}${unit} (${limitKindName(p.limitKind)} limit)${tail}`);
  }
  return lines;
}

/** The lines of `store modules`: the free space, one line per loaded module, then one per loaded service. */
export function modulesLines({ modules, services, total, space }) {
  const lines = [
    `arena free ${space.arenaFree} (largest ${space.arenaLargest}), dsp area free ${space.dspFree} (largest ${space.dspLargest}), ${total} module(s)`,
  ];
  for (const m of modules)
    lines.push(
      `${m.index}  ${m.name}  v${fmtVersion(m.version)}  needs ${fmtVersion(m.needs)}  ` +
        `cf ${hex(m.cf_base)}+${hex(m.cf_size)}  dsp ${hex(m.dsp_off)}+${hex(m.dsp_len)}  rows ${hex(m.rows)}  ` +
        `types ${m.types.length ? m.types.join(',') : '-'}  faults ${m.faults}${m.guard_off ? '  GUARD OFF' : ''}`,
    );
  for (const s of services ?? [])
    lines.push(
      `${s.index}  ${s.name}  service v${fmtVersion(s.version)}  cf ${hex(s.cf_base)}+${hex(s.cf_size)}  file ${s.hash}`,
    );
  return lines;
}

/** The file of a `put` and the path it goes to; read before the device is opened. */
function localFile(local, remote) {
  if (!statSync(local).isFile()) throw new Error(`${local}: not a file`);
  return { bytes: Uint8Array.from(readFileSync(local)), to: remote ?? storePath(path.basename(local)) };
}

const RUN = {
  async info(session, _rest, log) {
    const info = await session.info();
    const pools = hasCap(info, 'POOLS') ? await session.capacity() : null;
    for (const line of infoLines(info, pools)) log(line);
  },
  async ls(session, [prefix], log) {
    for (const e of await session.list(prefix)) log(`${e.path}\t${e.size}\t${e.hash}`);
  },
  async modules(session, _rest, log) {
    for (const line of modulesLines(await session.loaded())) log(line);
  },
  async put(session, _rest, log, { bytes, to }) {
    const started = performance.now();
    await session.put(to, bytes);
    if (!(await session.verifyFile(to, bytes))) throw new Error(`${to}: the file on the card differs from the upload`);
    const seconds = ((performance.now() - started) / 1000).toFixed(1);
    log(`${to}: ${bytes.length} bytes in ${seconds} s (hash checked on the device)`);
  },
  async rm(session, [target], log) {
    await session.delete(target);
    log(`removed ${target}`);
  },
  clear: (session) => session.clear(),
  mkdir: (session, [folder]) => session.mkdir(folder),
  mv: (session, [from, to]) => session.rename(from, to),
};

/**
 * One `wb store` command. `portGiven` says that `--port` was on the command line; `withSession` opens the target and runs its argument
 * on the session. A command without a target, or with wrong words, fails before anything is opened. `setStatus(1)` reports a
 * failure. Success reports nothing, so it cannot hide an error that the log check of wb found when the link closed.
 */
export async function storeCommand({
  sub,
  rest,
  opts,
  portGiven,
  withSession,
  fail,
  setStatus,
  log = console.log,
  error = console.error,
}) {
  if (!Object.hasOwn(ARGS, sub ?? '') || rest.length < ARGS[sub][0] || rest.length > ARGS[sub][1]) fail(USAGE);
  if (opts.emu && portGiven) fail('store commands take one target: --port or --emu, not both');
  if (!opts.emu && !(portGiven && opts.port.trim()))
    fail('store commands need a target: --port SUB (a part of the MIDI port name) or --emu [--run-dir DIR]');
  const report = (e) => {
    error(`error: ${errorText(e)}`);
    setStatus(1);
  };
  let file;
  try {
    if (sub === 'put') file = localFile(...rest);
  } catch (e) {
    report(e);
    return;
  }
  await withSession(async (session) => {
    try {
      await RUN[sub](session, rest, log, file);
    } catch (e) {
      report(e);
    }
  });
}
