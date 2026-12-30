// What one Nx graph build has read. A build asks for the same device files, headers and manifests thousands of times, so each
// answer is worked out once. Nothing is kept after a build: the Nx daemon and the tools outlive one state of the files.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { basename, dirname } from 'node:path';

let answers; // Map<string, unknown> while a build runs

// Arrays and plain objects only: a shared answer that a caller changes fails loudly.
const freeze = (value) => {
  if (value === null || typeof value !== 'object') return value;
  const proto = Object.getPrototypeOf(value);
  if (!Array.isArray(value) && proto !== Object.prototype && proto !== null) return value;
  Object.values(value).forEach(freeze);
  return Object.freeze(value);
};

/** Run BUILD, which must be synchronous, as one graph build; a nested call joins the one that runs. */
export const graphBuild = (build) => {
  if (answers) return build();
  answers = new Map();
  try {
    const result = build();
    if (typeof result?.then === 'function') throw new Error('graphBuild: the build must be synchronous');
    return result;
  } finally {
    answers = undefined;
  }
};

/** An Nx `createNodesV2` entry whose every call is one graph build. */
export const graphNodes = (glob, nodes) => [glob, (...args) => graphBuild(() => nodes(...args))];

/** The answer for KEY: worked out once per graph build, and every time outside one. */
export const once = (key, work) => {
  if (!answers) return work();
  if (answers.has(key)) return answers.get(key);
  const answer = freeze(work());
  answers.set(key, answer);
  return answer;
};

export const readText = (path) => once(`text\0${path}`, () => readFileSync(path, 'utf8'));
export const exists = (path) => once(`exists\0${path}`, () => existsSync(path));
// The entries of a folder by name (undefined: no such folder). A build asks for tens of thousands of possible header paths in few folders.
const entries = (dir) =>
  once(`entries\0${dir}`, () => {
    try {
      return new Map(readdirSync(dir, { withFileTypes: true }).map((entry) => [entry.name, entry]));
    } catch (error) {
      if (['ENOENT', 'ENOTDIR', 'ENAMETOOLONG'].includes(error.code)) return undefined; // the "path" can be any text of a manifest
      throw error;
    }
  });
const statIsFile = (path) => statSync(path, { throwIfNoEntry: false })?.isFile() ?? false;
export const isFile = (path) => {
  if (!answers) return statIsFile(path);
  const entry = entries(dirname(path))?.get(basename(path));
  if (!entry) return false;
  return entry.isSymbolicLink() ? once(`file\0${path}`, () => statIsFile(path)) : entry.isFile();
};
