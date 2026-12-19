/**
 * Keeps only the newest of overlapping requests, so a slow answer cannot overwrite a newer one.
 *
 *   const lookups = newest();
 *   async function load() {
 *     const current = lookups.begin();
 *     const found = await api.something();
 *     if (current()) list.value = found;
 *   }
 *
 * `begin()` returns a check that stays true until the next `begin()` or a `drop()`; `still()`
 * returns the same kind of check for what is current now, without starting anything; `drop()`
 * makes every answer still on its way stale (a dialog closing, a repository switch).
 */
export function newest() {
  let n = 0;
  return {
    begin(): () => boolean {
      const mine = ++n;
      return () => mine === n;
    },
    still(): () => boolean {
      const mine = n;
      return () => mine === n;
    },
    drop(): void {
      n++;
    },
  };
}
