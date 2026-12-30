// The module files this app installed on the target since its last boot. What the runtime said of such a file at that boot (LOADS) is about what was
// there before the install, so it says nothing until the next boot. Forgotten at a restart and at a change of target.

export function createInstalledSinceBoot() {
  const paths = new Set<string>();
  return {
    /** The card paths, live: a reader of them sees every later change. */
    paths: paths as ReadonlySet<string>,
    add(path: string): void {
      paths.add(path);
    },
    /** A live load or reload gives a new verdict of the file that is there now. */
    forget(changed: readonly string[]): void {
      for (const path of changed) paths.delete(path);
    },
    clear(): void {
      paths.clear();
    },
  };
}
