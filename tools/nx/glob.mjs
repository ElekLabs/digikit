// `matchesGlob` of `node:path` with each pattern compiled once: Node compiles it again on every call, which is most of the time of a check that
// matches many paths. Same matcher (minimatch, the one Nx pins) with the options Node passes it (lib/internal/fs/glob.js `matchGlobPattern`).
import { createRequire } from 'node:module';

const { Minimatch } = createRequire(createRequire(import.meta.url).resolve('nx/package.json'))('minimatch');

const windows = process.platform === 'win32';
const OPTIONS = {
  nocase: windows || process.platform === 'darwin',
  windowsPathsNoEscape: true,
  nonegate: true,
  nocomment: true,
  optimizationLevel: 2,
  platform: windows ? 'win32' : 'posix',
  nocaseMagicOnly: true,
};

const compiled = new Map();

/** @type {(path: string, pattern: string) => boolean} */
export const matchesGlob = (path, pattern) => {
  let matcher = compiled.get(pattern);
  if (!matcher) {
    matcher = new Minimatch(pattern, OPTIONS);
    compiled.set(pattern, matcher);
  }
  return matcher.match(path);
};
