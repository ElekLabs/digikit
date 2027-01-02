// The sources of sound of a device: its tracks that have a path, each with its name, and the inputs that no
// track has. The tracks of one kind share a picture; an input has its own.
import type { Topology } from '@digi/devices/topology';

export interface PathSource {
  /** What the source's picture goes by: a kind of track, or the id of an input's node. */
  picture: string;
  name: string;
  /** None for an input. */
  kind?: string;
}

type Paths = Pick<Topology, 'paths' | 'inputPaths'>;

export const picturesOf = ({ paths, inputPaths }: Paths) => [...Object.keys(paths), ...Object.keys(inputPaths)];

/** The node ids that the sound of a picture's source can pass. */
export const pathOf = ({ paths, inputPaths }: Paths, picture: string): readonly string[] =>
  paths[picture] ?? inputPaths[picture] ?? [];

const nameOf = (topology: Topology, id: string) => topology.nodes.find((node) => node.id === id)?.name ?? id;

/** The tracks, numbered over those with a path, then the inputs. */
export function sourcesOf(
  groups: readonly { kind: string; count: number; name: string }[],
  topology: Topology,
): PathSource[] {
  let number = 0;
  const tracks = groups.flatMap(({ kind, count, name }) =>
    topology.paths[kind]
      ? Array.from({ length: count }, () => ({ picture: kind, kind, name: name.replace('{n}', String(++number)) }))
      : [],
  );
  const inputs = Object.keys(topology.inputPaths).map((id) => ({ picture: id, name: nameOf(topology, id) }));
  return [...tracks, ...inputs];
}

/** The names of the sources that feed a node from outside what is shown. */
export function alsoFrom(topology: Topology, id: string, shown: ReadonlySet<string>): string[] {
  const feeders = topology.edges.filter((edge) => edge.to === id && !shown.has(edge.from)).map((edge) => edge.from);
  const kinds = Object.keys(topology.paths);
  return picturesOf(topology)
    .filter((picture) => feeders.some((feeder) => pathOf(topology, picture).includes(feeder)))
    .map((picture) => {
      if (!topology.paths[picture]) return nameOf(topology, picture);
      return kinds.length > 1 ? `${picture[0]!.toUpperCase()}${picture.slice(1)} tracks` : 'Tracks';
    });
}
