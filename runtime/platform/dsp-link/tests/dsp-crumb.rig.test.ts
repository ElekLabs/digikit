/**
 * The breadcrumb a service writes around a module call, every writer of it: the machines service and the fx service, DT2 and DN2, on the SHARC-only
 * rig. On a core with [dsp.reply] it goes into the header of both reply records and into the word the block tail copies. On a core from before it
 * goes into whole words of the records; a service file from before writes those on any core, and a core with [dsp.reply] gives it a scratch area for
 * records (dsp-stats.rig.test.ts). The records are filled first: a write that also changes a word it should not is seen.
 */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  CODE_BASE,
  DATA_BASE,
  REPLY_CRUMB_SLOT,
  REPLY_HDR_CRUMB,
  REPLY_SCRATCH_BYTES,
  ROOT,
  STOCK_BP,
  SW_ALIAS_BASE,
  assembleSource,
  link,
  nw,
  openRig,
  placeData,
  sharcIncludeDirs,
  type CallResult,
  type Op,
} from '@digi/sharc-rig-kit';
import { describe, expect, it } from 'vitest';

/** Stand-ins: the two records, the tables of their addresses, the slot block, the targets, and one area for every other symbol of a service. */
const [REC_A, REC_B, RECS, SLOTS, TARGETS, KEEP, OTHER] = [
  0x20090000, 0x20092000, 0x20094000, 0x20094100, 0x20094200, 0x20094300, 0x20095000,
];
const REC_WORDS = 0x2af;
const HEADER_MAGIC = 0x20d1a6;
const u32 = (n: number): number => n >>> 0;
const stock = (k: number): number => u32(Math.imul(k + 1, 0x9e3779b1));

interface Writer {
  name: string;
  source: string;
  routine: string;
  /** The service's table of record addresses. */
  table: string;
  /** Registers of the call, and the words it reads. */
  regs: Record<string, number>;
  pokes: [string, number, number][];
  /** The breadcrumb it writes, and the record words an old core reads it from. */
  crumb: number;
  whole: Record<number, number>;
}

const MACHINES = 'services/machines/dks';
const FX = 'services/fx/dks';
const ROW = 0x20096000;
// stage 4, voice 3, type 9
const DT2_CRUMB = u32(4 | (3 << 8) | (9 << 16));
const WRITERS: Writer[] = [
  {
    name: 'machines DT2',
    source: `${MACHINES}/dsp/dispatch-dt2.s`,
    routine: '_dv_crumb',
    table: '_dv_rec',
    regs: { R3: 4 },
    pokes: [
      ['_dv_bcw', 0, DT2_CRUMB & ~0xff],
      ['_dv_diag', 13, 21],
      ['_dv_diag', 14, 20],
    ],
    crumb: DT2_CRUMB,
    whole: { 192: DT2_CRUMB, 45: HEADER_MAGIC, 193: 21, 213: 20 },
  },
  {
    name: 'machines DN2',
    source: `${MACHINES}/dsp/dispatch-dn2.s`,
    routine: '_dv_mark',
    table: '_dv_rec',
    regs: { R6: 4, R7: 0xffffffff },
    pokes: [
      ['_dv_t', 0, 3],
      ['_dv_typ', 0, 9],
    ],
    crumb: DT2_CRUMB,
    whole: { 192: DT2_CRUMB, 45: HEADER_MAGIC },
  },
  ...(['dt2', 'dn2'] as const).map((device): Writer => {
    // the first row of the table, route 0: stage 4 | site 2 << 8
    const mark = u32(4 | (2 << 8));
    return {
      name: `fx ${device.toUpperCase()}`,
      source: `${FX}/dsp/fx-${device}.s`,
      routine: '_fx_mark',
      table: '_fx_rec',
      regs: { I4: ROW, R5: 4, R6: 0xffffffff },
      pokes: [],
      crumb: mark,
      whole: { 297: mark, 45: HEADER_MAGIC },
    };
  }),
];

/** The text of a source and of the includes beside it. */
function sources(file: string): string {
  const text = readFileSync(file, 'utf8');
  const own = [...text.matchAll(/^#include "([^"]+)"/gm)].map(([, inc]) => {
    const at = path.join(path.dirname(file), inc!);
    return existsSync(at) ? sources(at) : '';
  });
  return [text, ...own].join('\n');
}

/** A stand-in for every `.EXTERN` of a service: code it jumps to at a stock address, data in its own area. */
function standIns(file: string): Record<string, number> {
  const text = sources(file);
  const names = [...new Set([...text.matchAll(/^\.EXTERN\s+(\w+)/gm)].map(([, name]) => name!))];
  const isCode = (name: string) => new RegExp(`(JUMP|CALL)\\s+${name}\\b|= ${name};\\s*(// code)?\\n\\s*JUMP`).test(text);
  return Object.fromEntries(names.map((name, k) => [name, isCode(name) || name.startsWith('_fw_') ? STOCK_BP : OTHER + 0x100 * k]));
}

async function run(w: Writer, core: { slot: number; records: [number, number] }) {
  const file = path.join(ROOT, w.source);
  const object = assembleSource(file, sharcIncludeDirs(path.join(file, '../..')));
  const layout = placeData([object], DATA_BASE);
  const externs = standIns(file);
  Object.assign(externs, { _dl_slots: SLOTS, [w.table]: RECS, _fx_table: ROW, ...layout.data });
  const linked = link(object, CODE_BASE, externs);
  const { port } = await openRig({
    return_sw: STOCK_BP,
    breaks: [STOCK_BP],
    code: [{ address: SW_ALIAS_BASE + 2 * linked.baseSw, hex: linked.codeBoot }],
    ops: [],
  });
  try {
    const poke: [number, number][] = [];
    for (const [address, words] of [
      [REC_A, REC_WORDS],
      [REC_B, REC_WORDS],
    ] as const)
      for (let k = 0; k < words; k++) poke.push([nw(address) + k, stock(k)]);
    for (let k = 0; k < 16; k++) poke.push([nw(SLOTS) + k, k === REPLY_CRUMB_SLOT ? core.slot : 0]);
    for (const [k, v] of [core.records[0], core.records[1], 0].entries()) poke.push([nw(RECS) + k, v]);
    for (const [k, v] of [REC_A + 4 * REPLY_HDR_CRUMB, REC_B + 4 * REPLY_HDR_CRUMB, KEEP].entries()) poke.push([nw(TARGETS) + k, v]);
    for (let k = 0; k < 24; k++) poke.push([nw(ROW) + k, 0]);
    for (const [name, word, value] of w.pokes) poke.push([nw(externs[name]!) + word, u32(value)]);
    const ops: Op[] = [
      { poke },
      {
        call: {
          pc: linked.symbols[w.routine]!,
          regs: { ...w.regs, M5: 0, M6: 1, L1: 0, L4: 0 },
          max_steps: 2000,
          reads: [
            [nw(REC_A), REC_WORDS],
            [nw(REC_B), REC_WORDS],
            [nw(KEEP), 1],
          ],
          read_regs: [],
        },
      },
    ];
    const [res] = (await port.run(ops)) as [CallResult];
    expect(res.halt, `${w.routine} returns`).toBe('breakpoint');
    /** The words of a record that changed, by index. */
    const changed = (words: (number | null)[]) =>
      Object.fromEntries(words.flatMap((v, k) => (u32(v ?? 0) === stock(k) ? [] : [[k, u32(v ?? 0)]])));
    return { a: changed(res.reads[0]!), b: changed(res.reads[1]!), keep: res.reads[2]![0] };
  } finally {
    await port.close();
  }
}

for (const w of WRITERS) {
  describe(`the breadcrumb of the ${w.name} writer`, () => {
    it('on a core with [dsp.reply] it is in the header word of both records, and nowhere in their rows', async () => {
      const got = await run(w, { slot: TARGETS, records: [REC_A, REC_B] });
      const crumb = w.table === '_fx_rec' ? u32(w.crumb | 0x80000000) : w.crumb;
      expect(got).toEqual({ a: { [REPLY_HDR_CRUMB]: crumb }, b: { [REPLY_HDR_CRUMB]: crumb }, keep: crumb });
    });

    it('on a core from before it is in the whole words that core reads, and it fits the scratch area', async () => {
      const got = await run(w, { slot: 0, records: [REC_A, REC_B] });
      expect([got.a, got.b]).toEqual([w.whole, w.whole]);
      expect(4 * Math.max(...Object.keys(w.whole).map(Number)) + 4).toBeLessThanOrEqual(REPLY_SCRATCH_BYTES);
    });
  });
}
