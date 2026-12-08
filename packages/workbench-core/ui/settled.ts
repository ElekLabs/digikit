import type { Resource } from 'solid-js';

/**
 * The value a resource holds now, or undefined while it has none. Reading `resource()` or `resource.latest` of a resource that has not
 * resolved yet suspends the nearest Suspense, which is the root and shows the boot screen over the whole window; this never suspends.
 */
export function settled<T>(resource: Resource<T>): T | undefined {
  return resource.state === 'ready' || resource.state === 'refreshing' ? resource.latest : undefined;
}
