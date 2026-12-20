import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { compileHost } from './host-c.ts';

/** The steps (0-based, below `length`) that the module's own generator plays in pass `pass`: the C of the module built for the host (tests/mask-driver.c), so a test derives its expectation from the generator and not from a copy of it. */
export function generatorSteps(generator: string, density: number, variant: number, pass: number, length: number): number[] {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-mask-'));
  try {
    const binary = path.join(directory, 'mask');
    compileHost(binary, 'mask-driver.c', ['generators.c', 'name_hash.c']);
    const bits = execFileSync(binary, [generator, density, variant, pass, length].map(String), { encoding: 'utf8' }).trim();
    return Array.from({ length }, (_, step) => step).filter((step) => bits[step] === '1');
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}
