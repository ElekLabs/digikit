/** The 24-bit hash of a run-time machine's global id `<module id>:<machine id>`: the low 24 bits of FNV-1a 32. */
export function machineHash(module: string, machine: string): number {
  let h = 0x811c9dc5;
  for (const b of Buffer.from(`${module}:${machine}`)) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return h & 0xffffff;
}
