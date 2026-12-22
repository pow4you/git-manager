// The order of the repository picker: favourites first, then the last changed, then by name.
import type { RepoEntry } from "@/gateway/repositories";

export function sortRepos<T extends RepoEntry>(
  list: readonly T[],
  isFavourite: (r: T) => boolean,
  edited: (r: T) => number | null | undefined,
): T[] {
  return [...list].sort(
    (a, b) =>
      Number(isFavourite(b)) - Number(isFavourite(a)) ||
      (edited(b) ?? 0) - (edited(a) ?? 0) ||
      a.name.localeCompare(b.name),
  );
}
