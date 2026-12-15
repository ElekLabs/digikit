import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

const directory = import.meta.dirname;

test("the voice host installs the types it holds again after a peer restart, once, and gates its calls on PeerLink", () => {
  const build = mkdtempSync(join(tmpdir(), "peer-audio-voice-reconcile-"));
  try {
    const binary = join(build, "voice-reconcile");
    execFileSync(
      "cc",
      [
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-I",
        join(directory, "../../../../sdk/include"),
        "-I",
        join(directory, "../../../../ports/bindings/include"),
        join(directory, "voice-reconcile.c"),
        join(directory, "../src/main/voice_host.c"),
        join(directory, "../src/main/voice_job.c"),
        join(directory, "../src/main/voice_payload.c"),
        join(directory, "../src/main/voice_reconcile.c"),
        join(directory, "../src/main/owner_map.c"),
        join(directory, "../src/main/sample_store.c"),
        join(directory, "../src/main/pump.c"),
        "-o",
        binary,
      ],
    );
    expect(() => execFileSync(binary, { timeout: 120_000 })).not.toThrow();
  } finally {
    rmSync(build, { recursive: true, force: true });
  }
});
