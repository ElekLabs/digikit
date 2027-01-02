// The topology of every device with a chain file (what is connected with what), as `patchkit gen` writes it from
// packages/device-model. This file is the one place that knows the JSON.
import file from './gen/topology.json' with { type: 'json' };

export interface TopologyNode {
  id: string;
  name: string;
  /** The kinds of track that each have the node; empty for a node that all tracks share. */
  tracks: readonly string[];
  /** `modulePlace`: a place where a module can sit. */
  owner: 'stock' | 'modulePlace';
  /** An analog circuit: digikit never writes it. */
  analog: boolean;
  /** Read from the firmware. */
  checked: boolean;
  part?: string;
  /** Where a module can sit, such as `send`. */
  site?: string;
  /** The knob that moves the node in the path. */
  setBy?: string;
  /** What would settle a node that is not checked. */
  open?: string;
}

export interface TopologyEdge {
  from: string;
  to: string;
  checked: boolean;
}

export interface Topology {
  nodes: readonly TopologyNode[];
  edges: readonly TopologyEdge[];
  /** The node ids of each kind of track, in the order of the sound. */
  paths: Readonly<Record<string, readonly string[]>>;
}

/** By the file stem of the device. */
export const topologies = file as unknown as Readonly<Record<string, Topology>>;
