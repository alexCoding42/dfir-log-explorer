import { Fragment } from "react";

export function literalSearch(search: string): RegExp | null {
  return search
    ? new RegExp(search.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu")
    : null;
}

export function SearchHighlight({
  text,
  pattern,
}: {
  text: string | number;
  pattern: RegExp | null;
}) {
  if (!pattern) return text;
  const value = String(text);
  let end = 0;
  const matches = [];
  for (const { 0: hit, index } of value.matchAll(pattern)) {
    const before = value.slice(end, index);
    end = index + hit.length;
    matches.push(
      <Fragment key={index}>
        {before}
        <mark className="search-match">{hit}</mark>
      </Fragment>,
    );
    // A very small term can occur thousands of times in a long source line.
    if (matches.length === 500) break;
  }
  return (
    <>
      {matches}
      {value.slice(end)}
    </>
  );
}
