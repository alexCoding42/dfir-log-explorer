import { expect, test } from "@playwright/test";
import type { EventDetail } from "../../src/types";
import { mockDesktop } from "./support/mock-desktop";

test("Linux Audit opens the original interleaved lines in the lower inspector", async ({
  page,
}) => {
  const first = "type=SYSCALL msg=audit(1798286100.101:801): success=yes";
  const second = "type=USER_LOGIN msg=audit(1798286101.101:802): res=success";
  const third =
    'type=PATH msg=audit(1798286100.101:801): name="/srv/labo/rapport.txt"';
  const event: EventDetail = {
    id: 1,
    sourceId: 1,
    lineNumber: 1,
    endLineNumber: 3,
    byteOffset: 0,
    preview: first,
    parser: "auditd",
    parseStatus: "parsed",
    timestamp: "2026-12-26T09:15:00.101Z",
    timestampMs: 1798286100101,
    jsonFields: {
      "audit.id": "1798286100.101:801",
      "audit.recordTypes": "SYSCALL, PATH",
    },
    sourceIp: null,
    method: null,
    path: null,
    protocol: null,
    status: null,
    responseBytes: null,
    referrer: null,
    userAgent: null,
    parseError: null,
    raw: [first, third].join("\n"),
    rawHex: null,
    rawLines: [
      { lineNumber: 1, byteOffset: 0, text: first },
      { lineNumber: 3, byteOffset: 122, text: third },
    ],
  };
  await mockDesktop(page, {
    summary: {
      id: 1,
      name: "audit.log",
      provenance: "/fixtures/audit.log",
      parserMode: "auditd",
      sha256: "a".repeat(64),
      totalEvents: 2,
      totalLines: 3,
      totalBytes: 195,
      partialEvents: 0,
      unparsedEvents: 0,
      parsedEvents: 2,
      textEvents: 0,
      warningEvents: 0,
      elapsedMs: 1,
    },
    events: [
      event,
      {
        ...event,
        id: 2,
        lineNumber: 2,
        endLineNumber: 2,
        byteOffset: first.length + 1,
        preview: second,
        raw: second,
        rawLines: [
          { lineNumber: 2, byteOffset: first.length + 1, text: second },
        ],
        jsonFields: {
          "audit.id": "1798286101.101:802",
          "audit.recordTypes": "USER_LOGIN",
        },
      },
    ],
  });

  await page.goto("/");
  await page.getByLabel("Parser format").selectOption("auditd");
  await page
    .getByRole("button", { name: "Import log file", exact: true })
    .click();
  await expect(page.getByText("1–2 of 2 events")).toBeVisible();
  await page.getByRole("textbox", { name: "Search logs" }).fill("rapport.txt");
  await expect(page.getByText("1–1 of 1 events")).toBeVisible();
  await page.getByRole("row").filter({ hasText: "type=SYSCALL" }).click();
  const inspector = page.getByRole("complementary", { name: "Event details" });
  await expect(inspector.getByRole("tab", { name: "Raw Log" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(
    inspector.getByText("/fixtures/audit.log").first(),
  ).toBeVisible();
  const evidence = inspector.getByRole("list", {
    name: "Original Linux Audit lines",
  });
  await expect(evidence.getByRole("listitem")).toHaveCount(2);
  await expect(evidence.getByText("Line 1 · byte offset 0")).toBeVisible();
  await expect(evidence.getByText("Line 3 · byte offset 122")).toBeVisible();
  await expect(evidence.getByText(third)).toBeVisible();
  await expect(inspector.getByText("Source #1 · audit.log")).toBeAttached();
  const table = (await page.locator(".table-scroll").boundingBox())!;
  expect((await inspector.boundingBox())!.y).toBeGreaterThan(
    table.y + table.height,
  );
  await inspector.getByRole("tab", { name: "Details" }).click();
  await expect(
    inspector.getByText("SYSCALL, PATH", { exact: true }),
  ).toBeVisible();
});
