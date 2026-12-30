import { buildMantra } from '../build-harness.ts';

/**
 * The steps (from 0, below `length`) that a C generator plays in pass `pass`.
 * It runs the module's C on the host (mask-driver.c).
 */
export function generatorSteps(generator: string, density: number, variant: number, pass: number, length: number): number[] {
  const mask = buildMantra({ driver: 'generator/mask-driver.c', folders: ['generator'] });
  const bits = mask.run({ args: [generator, density, variant, pass, length].map(String) }).stdout;
  return Array.from({ length }, (_, step) => step).filter((step) => bits[step] === '1');
}
