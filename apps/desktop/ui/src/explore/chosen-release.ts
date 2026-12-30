/** The release the user chose, else the target's once it is identified, else the first. */
export function chosenRelease(
  chosen: string | undefined,
  releases: readonly { sha256: string }[],
  targetHash: string | undefined,
): string | undefined {
  if (chosen) return chosen;
  const hash = targetHash?.toLowerCase();
  return (releases.find((release) => release.sha256 === hash) ?? releases[0])?.sha256;
}
