import { resolveConfig } from "vite";
import { expect, test } from "vitest";

test("the dev server excludes Cargo build output from its file watcher", async () => {
  const config = await resolveConfig({}, "serve");
  const ignored = config.server.watch?.ignored;
  expect(ignored).toBeInstanceOf(RegExp);
  expect("/project/target/debug").toMatch(ignored as RegExp);
  expect("C:\\project\\src-tauri\\target\\debug").toMatch(ignored as RegExp);
  expect("/project/src/target-view.ts").not.toMatch(ignored as RegExp);
});
