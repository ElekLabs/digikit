// A test's input that must exist. A missing one fails with the line that says how to get it; no test skips on it.
import { existsSync } from 'node:fs';

/** `path`, which must exist. `how` says where it comes from. */
export const required = (path: string, how: string): string => {
  if (!existsSync(path)) throw new Error(`missing ${path}: ${how}`);
  return path;
};
