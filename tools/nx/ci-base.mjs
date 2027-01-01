// The base commit of a CI run: what ci.yml compares the checkout with (`nx affected`, the gate, the recipe check).
// `node tools/nx/ci-base.mjs` prints it on stdout for the event of the run (GITHUB_EVENT_NAME, GITHUB_EVENT_PATH).

import { execFileSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/**
 * `event`: the event name. `payload`: the event's JSON. `git`: runs git with the arguments and returns its trimmed output, or
 * undefined when it fails. Throws when there is no safe base.
 */
export function ciBase({ event, payload, git }) {
  const found = (sha, what) => {
    if (!sha) throw new Error(`no base for ${event}: ${what}`);
    return sha;
  };
  if (event === 'pull_request') {
    // The checkout is the merge of the head into main as it is now, and its first parent is what the PR changes against. The event's base can be older, and then what
    // main got since counts as changed by the PR. On a checkout that is no merge commit, HEAD^1 would select the last commit only.
    found(git(['rev-parse', '--verify', '--quiet', 'HEAD^2']), 'HEAD is not a merge commit');
    return found(git(['rev-parse', '--verify', '--quiet', 'HEAD^1']), 'HEAD has no first parent');
  }
  // the whole repository
  if (event === 'schedule' || event === 'workflow_dispatch')
    return found(git(['rev-list', '--max-parents=0', 'HEAD'])?.split('\n').at(-1), 'no root commit');
  if (event === 'merge_group') return found(payload.merge_group?.base_sha, 'the event has no merge_group.base_sha');
  if (event === 'push') return found(payload.before, 'the event has no before');
  throw new Error(`no base rule for the event ${event}`);
}

const git = (args) => {
  try {
    return execFileSync('git', args, { encoding: 'utf8' }).trim();
  } catch {
    return undefined;
  }
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const event = process.env.GITHUB_EVENT_NAME;
  try {
    const sha = ciBase({ event, payload: JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, 'utf8')), git });
    console.error(`base of this ${event} run: ${sha}`);
    console.log(sha);
  } catch (error) {
    console.error(`::error::${error.message}`);
    process.exitCode = 1;
  }
}
