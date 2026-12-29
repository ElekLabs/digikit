// What the address links of the workbench do. The shell provides it; without it an address is text.
import { createContext } from 'solid-js';
import type { CodeAddress } from '@digi/dk-session/code-address';
import type { FunctionAt } from './function-locator';

export interface AddressLinks {
  find(address: CodeAddress): Promise<FunctionAt | undefined>;
  /** Opens the function's page; `from` is the link, for the way back. */
  openFunction(at: FunctionAt, from: HTMLElement): void;
}

export const AddressLinksContext = createContext<AddressLinks>();
