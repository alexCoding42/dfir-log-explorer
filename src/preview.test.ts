import { expect, it } from "vitest";
import { previewBridge } from "./preview";

it("opens an empty interface and keeps local log access in the desktop app", async () => {
  expect((await previewBridge.caseSummary()).sources).toEqual([]);
  await expect(previewBridge.pickFile()).rejects.toThrow("desktop application");
  await expect(previewBridge.importFile("auto", () => {})).rejects.toThrow(
    "desktop application",
  );
});
