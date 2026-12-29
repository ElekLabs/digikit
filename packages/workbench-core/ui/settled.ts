import type { Resource } from 'solid-js';

/**
 * The value a resource holds now, or undefined while it has none. Reading `resource()` of a pending or refreshing resource, or
 * `resource.latest` of one that has not resolved yet, suspends the nearest Suspense, which replaces its content with the fallback; this
 * never suspends.
 */
export function settled<T>(resource: Resource<T>): T | undefined {
  return resource.state === 'ready' || resource.state === 'refreshing' ? resource.latest : undefined;
}
