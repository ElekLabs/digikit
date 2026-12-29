// What of an answer may be shown once the question has changed.

/** Results of the release asked for now; `stale` while they answer an earlier question, so they open nothing. */
export function shownResults<Request extends { sha256: string }, Found>(
  last: { request: Request; found: Found } | undefined,
  wanted: Request | undefined,
): { found: Found; stale: boolean } | undefined {
  if (!last || !wanted || last.request.sha256 !== wanted.sha256) return;
  return { found: last.found, stale: last.request !== wanted };
}

/** A page only of what is open now, in the release asked for now. */
export function shownPage<Item, Page extends { sha256: string; open: Item }>(
  last: Page | undefined,
  open: Item | undefined,
  sha256: string | undefined,
): Page | undefined {
  return last && last.open === open && last.sha256 === sha256 ? last : undefined;
}
