// The topology of every device with a chain file (what is connected with what), as `patchkit gen` writes it from
// packages/device-model. This file is the one place that knows the JSON.
import type { NodeKind } from './gen/node-kinds.ts';
import file from './gen/topology.json' with { type: 'json' };

export { NODE_KINDS, type NodeKind } from './gen/node-kinds.ts';

export type Proof = 'firmware' | 'manual' | 'none';

export interface TopologyNode {
  id: string;
  name: string;
  /** What the step does. */
  kind: NodeKind;
  /** The kinds of track that each have the node; empty for a node that all tracks share. */
  tracks: readonly string[];
  /** `modulePlace`: a place where a module can sit. */
  owner: 'stock' | 'modulePlace';
  /** An analog circuit: digikit never writes it. */
  analog: boolean;
  /** Where the fact comes from; `none`: neither the firmware nor the manual shows it. */
  proof: Proof;
  /** A node that it can also run after. */
  orAfter?: string;
  /** The anchor name of the DSP function that does the step. */
  fn?: string;
  /** The chain stage that runs it; none for an analog circuit. */
  stage?: string;
  part?: string;
  /** Where a module can sit, such as `send`. */
  site?: string;
  /** The knob that moves the node in the path. */
  setBy?: string;
}

export interface TopologyEdge {
  from: string;
  to: string;
  proof: Proof;
  /** A line that goes back to an earlier node; the paths follow it too. */
  feedback?: boolean;
}

export interface Topology {
  /** The OS release on which the facts were read. */
  readOn: string;
  nodes: readonly TopologyNode[];
  edges: readonly TopologyEdge[];
  /** The node ids of each kind of track, in the order of the sound. */
  paths: Readonly<Record<string, readonly string[]>>;
  /** The node ids that the sound of each source that no track has can pass, by the id of the source. */
  inputPaths: Readonly<Record<string, readonly string[]>>;
}

/** By the file stem of the device. */
export const topologies = file as unknown as Readonly<Record<string, Topology>>;
