import { readImports, readSdkDir, type Table } from '../../runtime-abi/src/sdk-decl.ts';

/**
 * The module contract (`sdk/decl/`) for TypeScript tests. The one reader of the folder is `packages/runtime-abi/src/sdk-decl.ts`; these are the views the tests read.
 */

/** One `[[import]]` of the contract, as far as the tests read it. */
export interface SdkImport {
  name: string;
  service?: string;
  since?: string;
  provided?: boolean;
}

/** A table of the contract (`readSdkTable<{ log: ... }>(root)`). */
export const readSdkTable = <T>(root: string): T => readSdkDir(root) as unknown as T;

/** `[runtime] version` of the contract: "major.minor.patch". */
export const sdkRuntimeVersion = (root: string): string => String((readSdkDir(root).runtime as Table).version);

/** Every `[[import]]` of the contract. */
export const sdkImports = (root: string): SdkImport[] => readImports(root) as unknown as SdkImport[];
