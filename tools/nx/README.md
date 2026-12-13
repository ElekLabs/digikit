# tools/nx

Nx plugins, the gate and their commands. The gate and its selection: [docs/TESTING.md](../../docs/TESTING.md).

## Byte manifests for repository moves

Install the development dependencies and module toolchains using the [README setup](../../README.md#setup). Provide DT2 1.17 and DN2 1.12 stock firmware in `firmware/`, or set `DIGI_FIRMWARE_DIR`. From a clean checkout of the baseline revision, run:

```sh
node tools/nx/byte-manifest.mjs write
```

The command writes `out/e8/manifest-dt2.json` and `out/e8/manifest-dn2.json`. Keep both files. Use `write --baseline DIR` to save them somewhere shared with another worktree. Once the moved paths build, run the comparison in a clean checkout:

```sh
node tools/nx/byte-manifest.mjs compare --baseline DIR --move-map moves.json
```

Omit `--baseline DIR` to read `out/e8` in the current checkout. The move map is a JSON object from old to new repository-relative file or directory paths, for example `{"modules/core/runtime":"runtime/core"}`. The most specific source path wins. It applies to baseline keys for generated files, tracked objects and entries in the core object checksum list. It does not rewrite paths embedded in artifacts.

For E8, write the baseline at `54529ca54`, the parent of the rename-only commit `7fc7827b5`. Use the [E8 directory map](../../docs/plans/e8-moves.json) from the comparison checkout.

```sh
node tools/nx/byte-manifest.mjs compare --baseline DIR --move-map docs/plans/e8-moves.json
```

The pack inventory is the declared outputs of the `pack` and `pack-aliases` targets. A declared pack that is missing fails the command; other files in `dist/modules/<device>/`, such as a fixture a device test packed for itself, are ignored.

Each manifest records the device's image, plan and address-map hashes for its patch sets and static acceptance root sets, and its packs (including aliases). Both record the pack verdicts, every output checked by `patchkit gen --check`, every tracked `build/*.dko.json` and the entries in `dist/bytes/core-objects.sha256`. The tool also rebuilds each tracked object in a temporary directory and records the fresh hash. The `source_sha256` of each tracked object is read from its provenance sidecar (`x.dko.prov.json`) and must match the fresh build's; the object hashes are plain file hashes. The generated-file list comes directly from `patchkit gen --check --paths`.

If preparation refreshes a tracked object, the command reports its path and exits. Review the object diff before running the comparison again. A matching comparison prints both devices and exits zero. Missing, unexpected, stale or changed artifacts fail the command. Both commands prepare packs, images and checksum lists through their Nx targets, with the regular cache and build locks. They start no emulator. Store the reports under ignored `out/` or outside the repository.

## Moved lines

```sh
node tools/nx/moved-lines.mjs --strict [BASE] [HEAD]
```

Static proof for a code move or split: removed and added lines match as multisets across files; the report lists counts, then new and gone lines per file, and shows import and visibility changes apart. `--strict` exits 1 when anything is new or gone. See [docs/TESTING.md](../../docs/TESTING.md) "Moved lines".
