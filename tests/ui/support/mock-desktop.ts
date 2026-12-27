import type { Page } from "@playwright/test";
import type { Bridge, EventDetail, SourceSummary } from "../../../src/types";
import accessFixture from "../../fixtures/apache-mixed-ui.json" with { type: "json" };
import { createFixtureBridge } from "./fixture-bridge";

type Fixture = { summary: SourceSummary; events: EventDetail[] };

function installBridge(bridge: Bridge) {
  const callbacks = new Map<number, (payload: unknown) => void>();
  let callbackId = 0;
  Object.assign(window, {
    isTauri: true,
    __TAURI_INTERNALS__: {
      transformCallback: (fn: (payload: unknown) => void) => {
        callbacks.set(++callbackId, fn);
        return callbackId;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      invoke: (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          case "pending_import":
            return null;
          case "case_summary":
            return bridge.caseSummary();
          case "parsing_profiles":
            return bridge.parsingProfiles();
          case "saved_searches":
            return bridge.savedSearches();
          case "put_saved_search":
            return bridge.putSavedSearch(
              args.id as number | null,
              args.name as string,
              args.query as Parameters<Bridge["putSavedSearch"]>[2],
            );
          case "delete_saved_search":
            return bridge.deleteSavedSearch(args.id as number);
          case "saved_search_query":
            return bridge.savedSearchQuery(args.id as number);
          case "pick_file":
            return bridge.pickFile();
          case "save_case":
            return bridge.saveCase();
          case "open_case":
            return bridge.openCase();
          case "close_case":
            return bridge.closeCase();
          case "cancel_import":
            return bridge.cancelImport();
          case "import_file": {
            let index = 0;
            const channel = args.onProgress as { id: number };
            return bridge.importFile(
              args.mode as Parameters<Bridge["importFile"]>[0],
              (message) => {
                callbacks.get(channel.id)?.({ index: index++, message });
              },
            );
          }
          case "query_events":
            return bridge.query(args.query as Parameters<Bridge["query"]>[0]);
          case "event_detail":
            return bridge.detail(args.id as number);
          default:
            throw new Error(`Unexpected fixture command: ${cmd}`);
        }
      },
    },
  });
}

export async function mockDesktop(
  page: Page,
  fixture = accessFixture as Fixture,
) {
  await page.addInitScript(
    `(${installBridge.toString()})( (${createFixtureBridge.toString()})(${JSON.stringify(fixture)}) );`,
  );
}
