// The tracks of a device that have a path of sound, each with its name. The numbers count only these tracks.

export interface PathTrack {
  kind: string;
  name: string;
}

export function tracksOf(
  groups: readonly { kind: string; count: number; name: string }[],
  paths: Readonly<Record<string, readonly string[]>>,
): PathTrack[] {
  let number = 0;
  return groups.flatMap(({ kind, count, name }) =>
    paths[kind] ? Array.from({ length: count }, () => ({ kind, name: name.replace('{n}', String(++number)) })) : [],
  );
}
