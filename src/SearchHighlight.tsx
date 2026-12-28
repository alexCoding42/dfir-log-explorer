import { Fragment } from "react";

function simpleLowercase(value: string) {
  // DuckDB lowers individual code points. Avoid JavaScript's expanded dotted
  // I and context-sensitive final sigma to keep the original text offsets.
  return value.replaceAll("İ", "I").replaceAll("Σ", "σ").toLowerCase();
}

export function literalSearch(search: string): string | null {
  return search ? simpleLowercase(search) : null;
}

export function matchesSearch(text: string | number, pattern: string | null) {
  return pattern !== null && simpleLowercase(String(text)).includes(pattern);
}

export function SearchHighlight({
  text,
  pattern,
}: {
  text: string | number;
  pattern: string | null;
}) {
  if (!pattern) return text;
  const value = String(text);
  const lowered = simpleLowercase(value);
  let end = 0;
  const matches = [];
  while (matches.length < 500) {
    const index = lowered.indexOf(pattern, end);
    if (index < 0) break;
    const before = value.slice(end, index);
    end = index + pattern.length;
    matches.push(
      <Fragment key={index}>
        {before}
        <mark className="search-match">{value.slice(index, end)}</mark>
      </Fragment>,
    );
  }
  return (
    <>
      {matches}
      {value.slice(end)}
    </>
  );
}
