/**
 * What a service writes around a module call, every writer of it: the machines service and the fx service, DT2 and DN2, on the SHARC-only rig. On a
 * core with [dsp.reply] that is one byte, who runs now, in both reply records: the module's number while it runs, 0 after. On a core from before it
 * is a breadcrumb in whole words of the records; a service file from before writes those on any core, and a core with [dsp.reply] gives it no record,
 * so it writes nothing. The records are filled first: a write that also changes a byte it should not is seen.
 */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  CODE_BASE,
  DATA_BASE,
  REPLY_WHO_BYTE,
  REPLY_WHO_EFFECT,
  REPLY_WHO_SLOT,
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
const [REC_A, REC_B, RECS, SLOTS, TARGETS, OTHER] = [
  0x20090000, 0x20092000, 0x20094000, 0x20094100, 0x20094200, 0x20095000,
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
  /** The registers of the return, the `who` number while the module runs, and the record words an old core reads the breadcrumb from. */
  back: Record<string, number>;
  who: number;
  whole: Record<number, number>;
}

const MACHINES = 'services/machines/dks';
const FX = 'services/fx/dks';
const ROW = 0x20096000;
/** The byte offset in an effect row of its route, in words (fx-rows.inc). */
const FX_ROUTE = Number(/#define FX_ROUTE (\d+)/.exec(readFileSync(path.join(ROOT, 'services/fx/dks/dsp/fx-rows.inc'), 'utf8'))![1]);
// stage 4, voice 3, type 9
const DT2_CRUMB = u32(4 | (3 << 8) | (9 << 16));
const WRITERS: Writer[] = [
  {
    name: 'machines DT2',
    source: `${MACHINES}/dsp/dispatch-dt2.s`,
    routine: '_dv_crumb',
    table: '_dv_rec',
    regs: { R3: 4 },
    back: { R3: 5 },
    // the third row of the voices registry
    who: 3,
    pokes: [
      ['_dv_g', 0, ROW + 3 * 96],
      ['_dv_bcw', 0, DT2_CRUMB & ~0xff],
      ['_dv_diag', 13, 21],
      ['_dv_diag', 14, 20],
    ],
    whole: { 192: DT2_CRUMB, 45: HEADER_MAGIC, 193: 21, 213: 20 },
  },
  {
    name: 'machines DN2',
    source: `${MACHINES}/dsp/dispatch-dn2.s`,
    routine: '_dv_mark',
    table: '_dv_rec',
    regs: { R6: 4, R7: 0xffffffff },
    back: { R6: 5, R7: 0xffffffff },
    who: 3,
    pokes: [
      ['_dv_row', 0, ROW + 3 * 96],
      ['_dv_t', 0, 3],
      ['_dv_typ', 0, 9],
    ],
    whole: { 192: DT2_CRUMB, 45: HEADER_MAGIC },
  },
  ...(['dt2', 'dn2'] as const).map((device): Writer => {
    // row byte offset 96, route 1: stage 4 | site 3 << 8
    const mark = u32(4 | (3 << 8) | (96 << 16));
    return {
      name: `fx ${device.toUpperCase()}`,
      source: `${FX}/dsp/fx-${device}.s`,
      routine: '_fx_mark',
      table: '_fx_rec',
      // the second row of the effect table, on the send route
      regs: { I4: ROW + 96, R5: 4, R6: 0xffffffff },
      back: { I4: ROW + 96, R5: 5, R6: 0xffffffff },
      pokes: [['_fx_table', (96 + 4 * FX_ROUTE) / 4, 1]],
      who: REPLY_WHO_EFFECT + 2 * 1 + 1,
      whole: { 297: mark, 45: HEADER_MAGIC },
    };
  }),
];

/** The DSP address, in a record, of the byte that says who runs now: the ColdFire's byte b is the DSP's byte b ^ 1. */
const WHO_AT = REPLY_WHO_BYTE ^ 1;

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

async function run(w: Writer, core: { slot: number; records: [number, number] }, regs: Record<string, number>) {
  const file = path.join(ROOT, w.source);
  const object = assembleSource(file, sharcIncludeDirs(path.join(file, '../..')));
  const layout = placeData([object], DATA_BASE);
  const externs = standIns(file);
  Object.assign(externs, { _dl_slots: SLOTS, [w.table]: RECS, _fx_table: ROW, _dv_table: ROW, ...layout.data });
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
    for (let k = 0; k < 16; k++) poke.push([nw(SLOTS) + k, k === REPLY_WHO_SLOT ? core.slot : 0]);
    for (const [k, v] of [core.records[0], core.records[1], 0].entries()) poke.push([nw(RECS) + k, v]);
    for (const [k, v] of [REC_A + WHO_AT, REC_B + WHO_AT].entries()) poke.push([nw(TARGETS) + k, v]);
    for (let k = 0; k < 4 * 24; k++) poke.push([nw(ROW) + k, 0]);
    for (const [name, word, value] of w.pokes) poke.push([nw(externs[name]!) + word, u32(value)]);
    const ops: Op[] = [
      { poke },
      {
        call: {
          pc: linked.symbols[w.routine]!,
          regs: { ...regs, M5: 0, M6: 1, L1: 0, L4: 0 },
          max_steps: 2000,
          reads: [
            [nw(REC_A), REC_WORDS],
            [nw(REC_B), REC_WORDS],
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
    return { a: changed(res.reads[0]!), b: changed(res.reads[1]!) };
  } finally {
    await port.close();
  }
}

for (const w of WRITERS) {
  describe(`what the ${w.name} writer puts into the records`, () => {
    // the who byte is the low byte of the top half of its DSP word: every other byte of both records stays
    const WORD = WHO_AT >> 2;
    const byte = (value: number) => ({ [WORD]: u32((stock(WORD) & 0xff00ffff) | (value << 16)) });

    it('on a core with [dsp.reply] it is the who byte of both records while the module runs, and 0 after', async () => {
      const core = { slot: TARGETS, records: [REC_A, REC_B] as [number, number] };
      const running = await run(w, core, w.regs);
      expect([running.a, running.b]).toEqual([byte(w.who), byte(w.who)]);
      const back = await run(w, core, w.back);
      expect([back.a, back.b]).toEqual([byte(0), byte(0)]);
    });

    it('on a core from before it is in the whole words that core reads', async () => {
      const got = await run(w, { slot: 0, records: [REC_A, REC_B] }, w.regs);
      expect([got.a, got.b]).toEqual([w.whole, w.whole]);
    });

    // what a service file from before [dsp.reply] finds on a core that has it: that core leaves its record pointers 0
    it('with no record it writes nothing', async () => {
      const got = await run(w, { slot: 0, records: [0, 0] }, w.regs);
      expect([got.a, got.b]).toEqual([{}, {}]);
    });
  });
}
