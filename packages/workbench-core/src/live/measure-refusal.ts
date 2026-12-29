// Why a target cannot be measured through the sampler service, in words for the user. Decided by what the target has, never by
// what it is.
export interface SamplerNeeds {
  /** The device profile has `[capabilities] sampler`. */
  capable: boolean;
  debugModule: boolean;
  service: boolean;
}

/** The first thing that is missing; undefined: the sampler can be asked. */
export function measureRefusal({ capable, debugModule, service }: SamplerNeeds): string | undefined {
  if (!capable) return 'This device cannot measure yet.';
  if (!debugModule) return 'Install the debug module to measure.';
  if (!service) return 'Measuring needs one more file.';
  return undefined;
}
