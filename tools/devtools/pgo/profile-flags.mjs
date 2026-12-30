// The RUSTFLAGS text of a build that uses a profile. It is not part of the key: `-no-pgo-warn-mismatch` only silences partial-mismatch warnings.
import { FLAGS_TEMPLATE } from './profile-key.mjs';

/**
 * The flag text for `profdata`. The path is the real content-named file (never the `current.profdata` link), so every worktree gives the same text
 * for the build cache, which keys on it. A cache key passes a stand-in for a path (`standIn`): resolving it would prefix the worktree's own folder.
 * @param {string} profdata
 * @param {{ realpath: (path: string) => string, standIn?: boolean }} options
 * @returns {string}
 */
export const useFlags = (profdata, { realpath, standIn = false }) =>
  `${FLAGS_TEMPLATE.replace('{profdata}', standIn ? profdata : realpath(profdata))} -Cllvm-args=-no-pgo-warn-mismatch`;
