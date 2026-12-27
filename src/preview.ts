import type { Bridge } from "./types";

async function desktopRequired(): Promise<never> {
  throw new Error("Open the desktop application to work with local logs.");
}

const caseSummary: Bridge["caseSummary"] = async () => ({
  name: "Temporary case",
  path: null,
  sources: [],
});

export const previewBridge: Bridge = {
  isDesktop: false,
  caseSummary,
  closeCase: caseSummary,
  parsingProfiles: async () => [],
  savedSearches: async () => [],
  putParsingProfile: desktopRequired,
  previewProfile: desktopRequired,
  putSavedSearch: desktopRequired,
  deleteSavedSearch: desktopRequired,
  savedSearchQuery: desktopRequired,
  saveCase: desktopRequired,
  openCase: desktopRequired,
  pickFile: desktopRequired,
  importFile: desktopRequired,
  cancelImport: desktopRequired,
  query: desktopRequired,
  detail: desktopRequired,
};
