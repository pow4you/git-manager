/**
 * `wanted`, or `wanted-2`, `wanted-3`... when a name in `taken` is the same, in upper or lower
 * case, or is in a folder of that name (git has no branch `feat` next to `feat/search`). Whether
 * a typed name can be used is for the backend to say (`branchNameProblem`).
 */
export function freeName(wanted: string, taken: Iterable<string>): string {
  const names = [...taken].map((n) => n.toLowerCase());
  const free = (name: string) => !names.some((n) => n === name || n.startsWith(`${name}/`));
  let name = wanted;
  for (let i = 2; !free(name.toLowerCase()); i++) name = `${wanted}-${i}`;
  return name;
}
