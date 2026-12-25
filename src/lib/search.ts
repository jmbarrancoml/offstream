const fold = (text: string) => text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase().trim();

/**
 * Filters a list the way people type: "malaga" finds "Málaga" and "san seb" finds "San Sebastián".
 * Items that start with the query come first, then those where a word does, then the rest.
 */
export function search<T>(items: T[], query: string, text: (item: T) => string): T[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return items;
  const found = items.flatMap((item) => {
    const target = fold(text(item));
    if (!words.every((word) => target.includes(word))) return [];
    const starts = words.every((word) => target.startsWith(word) || target.includes(` ${word}`));
    return [{ item, rank: starts ? (target.startsWith(words[0]) ? 0 : 1) : 2 }];
  });
  return found.sort((a, b) => a.rank - b.rank).map(({ item }) => item);
}
