// A formatter in the pre-commit hook rewrites the working tree and re-stages the file; for a file with unstaged changes that would
// commit the unstaged hunks too. The hook refuses those files instead.
/** The files whose working tree differs from the index (`differs(file)`), as the failure message the hook prints, or null. */
export function partialStagingMessage(files, differs) {
  const partial = files.filter(differs);
  if (partial.length === 0) return null;
  return partial
    .map((f) => `pre-commit: ${f} is partially staged; stage it fully (or \`git add -p\` again after \`mise run fmt\`)`)
    .join('\n');
}
