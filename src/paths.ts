/** The full path of a file git names (`src/a.ts`) in the folder `root`, with the root's own separators. */
export function pathIn(root: string, file: string): string {
  const sep = root.includes("\\") ? "\\" : "/";
  return root.replace(/[\\/]+$/, "") + sep + (sep === "\\" ? file.replace(/\//g, sep) : file);
}
