// What a box says of its node beside the name: what no line and no frame shows.
import type { TopologyNode } from '@digi/devices/topology';

/** `nameOf`: the name of the node with an id. */
export function wordsOf(node: TopologyNode, nameOf: (id: string) => string | undefined): string | undefined {
  if (node.analog) return 'Analog';
  if (node.owner === 'modulePlace') return 'Place for a module';
  return node.orAfter && `or after ${nameOf(node.orAfter)}`;
}
