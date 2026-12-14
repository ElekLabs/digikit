// Where a training came from: the commit it ran on and whether that commit is on origin/main. The stale-key fallback of the profile store takes
// records from main only (`isOnMain` in profile-store.mjs), so a branch's training never becomes everyone's newest profile.
export class TrainingOrigin {
  #run;

  /** @param {{ run: (argv: string[]) => { status: number | null, stdout: string } }} options  `run`: a command in the repository */
  constructor({ run }) {
    this.#run = run;
  }

  /** @returns {{ trained_commit?: string, on_main?: boolean }} nothing outside a git checkout */
  describe() {
    const head = this.#run(['git', 'rev-parse', '--verify', '--quiet', 'HEAD']);
    const commit = head.status === 0 ? head.stdout.trim() : '';
    if (!commit) return {};
    return {
      trained_commit: commit,
      on_main: this.#run(['git', 'merge-base', '--is-ancestor', commit, 'origin/main']).status === 0,
    };
  }
}
