// Version order for tags: the Tags section lists them newest first, and New tag suggests the next.

/** Compares tag names as dotted versions, newest first: v1.10 before v1.9, as `--sort=-v:refname`. */
export function compareVersions(a: string, b: string): number {
  return b.localeCompare(a, undefined, { numeric: true, sensitivity: "base" });
}

/** The next patch version after the newest tag that looks like one: v1.2.3 → v1.2.4; "" if none does. */
export function nextVersion(names: string[]): string {
  const versions = names.filter((n) => /^v?\d+(\.\d+)*$/.test(n)).sort(compareVersions);
  const last = versions[0];
  if (!last) return "";
  const parts = last.replace(/^v/, "").split(".").map(Number);
  parts[parts.length - 1]++;
  return `${last.startsWith("v") ? "v" : ""}${parts.join(".")}`;
}
