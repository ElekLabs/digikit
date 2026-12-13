import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/** The steps (0-based, below `length`) that the module's own generator plays in pass `pass`: the C of the module built for the host (tests/mask-driver.c), so a test derives its expectation from the generator and not from a copy of it. */
export function generatorSteps(generator: number, density: number, variant: number, pass: number, length: number): number[] {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-mask-'));
  try {
    const binary = path.join(directory, 'mask');
    const here = import.meta.dirname;
    const source = (name: string) => path.join(here, '../src/c/generators', name);
    execFileSync('cc', ['-std=c11', '-Wall', '-Wextra', '-Werror', path.join(here, 'mask-driver.c'), source('generators.c'), source('spiral.c'), source('gravity.c'), '-o', binary]);
    const bits = execFileSync(binary, [generator, density, variant, pass, length].map(String), { encoding: 'utf8' }).trim();
    return Array.from({ length }, (_, step) => step).filter((step) => bits[step] === '1');
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}
