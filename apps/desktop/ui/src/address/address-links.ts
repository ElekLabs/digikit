// What the address links of the workbench do. The shell provides it; without it an address is text.
import { createContext } from 'solid-js';
import type { FunctionAt, FunctionLocator } from './function-locator';

export interface AddressLinks {
  resolve: FunctionLocator['resolve'];
  /** Opens the function's page; `from` is the link, for the way back. */
  openFunction(at: FunctionAt, from: HTMLElement): void;
}

export const AddressLinksContext = createContext<AddressLinks>();
