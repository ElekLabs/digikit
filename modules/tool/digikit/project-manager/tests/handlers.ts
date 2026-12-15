import { memoryQueryService, type ServiceHandlers } from '@digi/module-ui';

type DescService = Parameters<typeof memoryQueryService>[0];

/** A full handler set for a test that needs only some methods: the others throw when called, so a test that reaches one fails loudly. */
export function handlersFor<D extends DescService>(desc: D, used: Partial<ServiceHandlers<D>>): ServiceHandlers<D> {
  const all: Record<string, unknown> = {};
  for (const method of desc.methods) {
    all[method.localName] =
      (used as Record<string, unknown>)[method.localName] ??
      (() => {
        throw new Error(`${method.localName}: not used in this test`);
      });
  }
  return all as ServiceHandlers<D>;
}
