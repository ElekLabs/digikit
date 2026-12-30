// A service's surface (what a module that needs the service links against) and the format of its committed baseline,
// services/<service>/dks/surface.toml. The reader lives in packages/runtime-abi (one reader of sdk/decl and the surface
// files); this file keeps the path `nx release version` and the version gate import.
export {
  abiSignature,
  parseBaseline,
  renderSurface,
  serviceName,
  surfaceChanges,
  surfaceOf,
} from '../../packages/runtime-abi/src/service-surface.ts';
export { providedImports, readDeclFiles, readSdk, readSdkDir } from '../../packages/runtime-abi/src/sdk-decl.ts';
