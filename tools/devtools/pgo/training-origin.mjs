// Where a training came from: the commit it ran on and whether that training may serve every lane. The stale-key fallback of the profile store takes
// records from main only (`isOnMain` in profile-store.mjs), so a branch's training, or a training of uncommitted edits, never becomes everyone's newest profile.
export class TrainingOrigin {
  #git;
  #ancestry;

  /** @param {{ git: (argv: string[]) => { status: number | null, stdout: string }, ancestry: (commit: string) => boolean }} options
   *   `git`: a git command in the repository (argv after `git`); `ancestry`: the store's query (whether a commit is on origin/main) */
  constructor({ git, ancestry }) {
    this.#git = git;
    this.#ancestry = ancestry;
  }

  /** @returns {{ trained_commit?: string, on_main?: boolean }} nothing outside a git checkout */
  describe() {
    const head = this.#git(['rev-parse', '--verify', '--quiet', 'HEAD']);
    const commit = head.status === 0 ? head.stdout.trim() : '';
    if (!commit) return {};
    return { trained_commit: commit, on_main: this.#onMain(commit) };
  }

  /** On main: HEAD is origin/main or an ancestor of it, and no tracked file differs from HEAD (a dirty tree trained code that is not on main). */
  #onMain(commit) {
    if (!this.#ancestry(commit)) return false;
    const dirty = this.#git(['status', '--porcelain', '--untracked-files=no']);
    return dirty.status === 0 && dirty.stdout.trim() === '';
  }
}
