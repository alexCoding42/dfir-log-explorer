import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import {
  literalSearch,
  matchesSearch,
  SearchHighlight,
} from "./SearchHighlight";

test("highlights literal matches using the same casing as DuckDB", () => {
  const pattern = literalSearch("istanbul.txt");
  expect(matchesSearch("İstanbul.txt", pattern)).toBe(true);
  expect(matchesSearch("İstanbul-txt", pattern)).toBe(false);
  expect(matchesSearch("οΣ", literalSearch("ος"))).toBe(false);
  expect(matchesSearch("οΣ", literalSearch("οσ"))).toBe(true);
  expect(
    renderToStaticMarkup(
      <SearchHighlight text="🗂 İstanbul.txt" pattern={pattern} />,
    ),
  ).toBe('🗂 <mark class="search-match">İstanbul.txt</mark>');
});
