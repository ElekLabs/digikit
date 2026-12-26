/** Row word 23 of the voice registry and its stereo bit, as sdk/dsp/contract/dk_dispatch.inc defines them for the DSP code. */
import { readFileSync } from 'node:fs';
import path from 'node:path';

const inc = readFileSync(path.resolve(import.meta.dirname, '../../../../sdk/dsp/contract/dk_dispatch.inc'), 'utf8');

function define(name: string): number {
  const found = new RegExp(`^#define ${name} (\\w+)$`, 'm').exec(inc);
  if (!found) throw new Error(`dk_dispatch.inc defines no ${name}`);
  return Number(found[1]);
}

export const ROW_STATE = define('DK_ROW_STATE');
export const ROW_STEREO = define('DK_ROW_STEREO');
