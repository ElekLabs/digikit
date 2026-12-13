/**
 * The stock DSP image as the base core of a rig: firmware section 7 (an ADI loader stream) read at run time from `out/sections/<id>/`,
 * never copied into a fixture. A suite that needs it uses `requireStock`: its tests skip with the reason when the firmware was not extracted.
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ROOT } from './rig.ts';

export interface StockImage {
  id: string;
  /** sha256 of section 7 (a different image is a different test) */
  sha256: string;
}

/** DN2 OS 1.12 */
export const DN2_112: StockImage = {
  id: 'dn2-1.12',
  sha256: '336e340aa0cdcd34e314cfa44849f709a3134f6bd4cd57dfc7e15702c83115e2',
};

/** The image's place relative to the checkout: a describe title must not carry the checkout path (test ids are compared across worktrees). */
export const stockRelPath = (image: StockImage): string => path.join('out/sections', image.id, 'section_7_BLOB.bin');

export const stockPath = (image: StockImage): string => path.join(ROOT, stockRelPath(image));

export const stockAvailable = (image: StockImage): boolean => existsSync(stockPath(image));

/**
 * A `beforeEach` hook of a suite that needs the image: without it each test skips with the reason as its note. The suite and test
 * names stay the same on every checkout, so the ledger of test ids does not depend on the extracted firmware.
 */
export const requireStock =
  (image: StockImage, available: boolean = stockAvailable(image)) =>
  (context: { skip: (note?: string) => never }): void => {
    if (!available) context.skip(`requires the original ${image.id} section 7 (${stockRelPath(image)})`);
  };

const loaded = new Map<string, string>();

/** The image's hex for `RigSetup.image`; the bytes are checked against the pinned hash. */
export function stockHex(image: StockImage): string {
  const known = loaded.get(image.id);
  if (known) return known;
  const bytes = readFileSync(stockPath(image));
  const hash = createHash('sha256').update(bytes).digest('hex');
  if (hash !== image.sha256) throw new Error(`${stockPath(image)} is not ${image.id} (sha256 ${hash})`);
  const hex = bytes.toString('hex');
  loaded.set(image.id, hex);
  return hex;
}
