// The name of a step as a page says it: with where it stands when another step of the device has the same name.
import type { TopologyNode } from '@digi/devices/topology';
import { GROUPS } from './frames.ts';

export function namesOf(nodes: readonly TopologyNode[]): (id: string) => string {
  return (id) => {
    const node = nodes.find((candidate) => candidate.id === id);
    if (!node) return id;
    if (!nodes.some((other) => other !== node && other.name === node.name)) return node.name;
    // a step of a track, else its stage; the analog effects that all tracks share have none
    const where = node.tracks.length ? 'track' : (node.stage ?? GROUPS.analogFx);
    return `${node.name} (${where})`;
  };
}
