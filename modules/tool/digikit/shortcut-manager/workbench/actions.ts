// What the page makes of the device's list and keys: the groups it shows and the key that an action's numbers stand for.
import type { Action, Key } from './gen/shortcuts_pb.js';

/** Names one action among all modules. */
export const actionId = (action: Pick<Action, 'module' | 'action'>) => `${action.module}/${action.action}`;

/** The actions of each module, in the order of the device's list: the module id and its action ids. */
export function moduleGroups(actions: readonly Action[]): Map<string, string[]> {
  const groups = new Map<string, string[]>();
  for (const action of actions) {
    const group = groups.get(action.moduleId);
    if (group) group.push(actionId(action));
    else groups.set(action.moduleId, [actionId(action)]);
  }
  return groups;
}

/** The key or key group that stands for `count` keys from `first`; undefined when the device names none. */
export function keyOf(keys: readonly Key[], first: number, count: number): Key | undefined {
  return keys.find((key) => key.first === first && key.count === count);
}
