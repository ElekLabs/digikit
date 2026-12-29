// The one way an address reads.
import { hexAddress, type CodeAddress } from '@digi/dk-session/code-address';
import { functionTitle } from '../firmware/explore/function-name';
import type { FunctionAt } from './function-locator';

/** The name the address maps give, else the database's function with the offset, else the raw address. */
export function addressText(code: CodeAddress, at?: FunctionAt): string {
  if (code.name) return code.name;
  if (!at) return hexAddress(code);
  const { offset } = at.function;
  return offset ? `${functionTitle(at.function)}+0x${offset.toString(16)}` : functionTitle(at.function);
}
