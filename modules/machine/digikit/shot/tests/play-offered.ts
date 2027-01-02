import fs from 'node:fs';

const source = (file: string) => fs.readFileSync(new URL(`../src/${file}`, import.meta.url), 'utf8');

/** What PLAY offers, in knob order, as it is stored: `DK_OFFERED` of src/module.c with the values of src/shot_play.h. */
export function playOffered(): number[] {
  const values = new Map([...source('shot_play.h').matchAll(/\b(SHOT_PLAY_\w+)\s*=\s*(\d+)/g)].map((m) => [m[1]!, Number(m[2])]));
  const names = /DK_OFFERED\(([^)]*)\)/.exec(source('module.c'))?.[1]?.split(',').map((n) => n.trim());
  const offered = names?.map((n) => values.get(n));
  if (!offered || offered.some((v) => v === undefined)) throw new Error('SHOT declares no offered PLAY options that this reads');
  return offered as number[];
}
