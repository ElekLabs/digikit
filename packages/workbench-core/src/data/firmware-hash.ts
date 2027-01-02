// Which firmware release a hash names: the hash of the stock update file, or of its booted main part.

export interface HashedFirmware {
  sha256: string;
  boot?: { mainSha256: string };
}

export function firmwareOf<F extends HashedFirmware>(releases: readonly F[], hash?: string): F | undefined {
  const wanted = hash?.toLowerCase();
  return releases.find((release) => [release.sha256, release.boot?.mainSha256].includes(wanted ?? ''));
}

/** Whether two hashes name one release of a device. */
export function sameRelease(releases: readonly HashedFirmware[], hash?: string, other?: string): boolean {
  if (!hash || !other) return false;
  if (hash.toLowerCase() === other.toLowerCase()) return true;
  const release = firmwareOf(releases, hash);
  return !!release && release === firmwareOf(releases, other);
}
