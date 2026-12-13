// Which stored record is the newest profile of a device. Decision only: the store lists the records, this chooses.

/**
 * The newest record: the by-key record with the latest training time, or the shared manifest when no by-key record is newer. A record from before the
 * time was recorded counts as oldest; a manifest without one counts as written when its file was (`manifest.time`). Equal times go by file time.
 * @param {{ record: object, time: number } | undefined} manifest the shared manifest.json and when it was trained (0 when unknown)
 * @param {{ record: object, trainedAt: number, fileTime: number }[]} candidates the by-key records whose profile file exists, in listing order
 * @returns {object | undefined} the record, or undefined when there is none at all
 */
export const pickNewest = (manifest, candidates) => {
  let newest;
  for (const c of candidates) {
    if (!newest || c.trainedAt > newest.trainedAt || (c.trainedAt === newest.trainedAt && c.fileTime > newest.fileTime))
      newest = c;
  }
  if (!manifest) return newest?.record;
  return newest && newest.trainedAt > manifest.time ? newest.record : manifest.record;
};
