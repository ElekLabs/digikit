// While a merge is in progress, a file whose staged content is the same as in HEAD or MERGE_HEAD came in from one side unchanged:
// the merge did not write it, so the pre-commit checks leave it to the commit that did.
/** Whether a staged blob id equals the file's blob id in HEAD or in MERGE_HEAD (null: not in that commit). */
export function takenFromEitherParent(stagedBlob, headBlob, mergeHeadBlob) {
  return stagedBlob !== null && (stagedBlob === headBlob || stagedBlob === mergeHeadBlob);
}
