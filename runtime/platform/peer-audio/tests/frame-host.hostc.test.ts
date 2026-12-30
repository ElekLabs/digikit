import { buildCHarness } from "@digi/test-support/c-harness";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const directory = import.meta.dirname;

test("the peer plays voices from the stock frame, guards them, and acknowledges the submitting ticket", () => {
  buildCHarness({
    sources: [
      join(directory, "frame-host.c"),
      join(directory, "../src/peer/frame.c"),
      join(directory, "../src/main/transport.c"),
      join(directory, "../src/main/pump.c"),
      join(directory, "../src/main/peer_link.c"),
      join(directory, "../src/main/peer_heartbeat.c"),
      join(directory, "../src/main/playhead.c"),
      // the native square-wave voice with fault triggers that this host test drives
      join(directory, "square-voice.c"),
    ],
    includes: [join(directory, "../../../../sdk/include"), join(directory, "../../../../ports/bindings/include")],
    defines: ["PEER_AUDIO_HOST_TEST"],
  }).run({ timeoutMs: 120_000 });
});

test("the copied receiver refers only to symbols relative to itself", () => {
  const object = JSON.parse(readFileSync(join(directory, "../build/peer-audio.dko.json"), "utf8"));
  const section = ".text.peer_audio";
  const local = new Set(
    object.symbols
      .filter((s: { section: string }) => s.section === section)
      .map((s: { name: string }) => s.name),
  );
  const relocs = object.relocs.filter((r: { section: string }) => r.section === section);
  expect(relocs.length).toBeGreaterThan(0);
  for (const { type, symbol } of relocs) {
    expect(type).toMatch(/^cf\.pc/);
    expect(local.has(symbol)).toBe(true);
  }
});

test("the copied receiver, voice host included, fits the DDR between its address and the state", () => {
  const object = JSON.parse(readFileSync(join(directory, "../build/peer-audio.dko.json"), "utf8"));
  const section = object.sections.find((s: { name: string }) => s.name === ".text.peer_audio");
  const layout = readFileSync(join(directory, "../build/gen/layout.h"), "utf8");
  const value = (name: string) => Number(new RegExp(`#define ${name} (\\d+)`).exec(layout)?.[1]);
  expect(section.size).toBeLessThanOrEqual(value("PA_STATE") - value("PA_RECEIVER"));
});
