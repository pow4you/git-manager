import { ref } from "vue";
import type iconData from "virtual:file-icons";

// File type icons (material-icon-theme), matched the way VS Code does: the whole file name
// first, then extensions from the longest ("d.ts", "spec.ts") to the shortest, else a plain file.
// The lookup loads on first use; the SVGs come from /file-icons/ one by one as they are shown.

const data = ref<typeof iconData | null>(null);
void import("virtual:file-icons").then((m) => (data.value = m.default));

/** Follows `data-theme` on <html>: some icons have a variant for light backgrounds. */
const light = ref(document.documentElement.dataset.theme !== "dark");
new MutationObserver(() => (light.value = document.documentElement.dataset.theme !== "dark")).observe(
  document.documentElement,
  { attributes: true, attributeFilter: ["data-theme"] },
);

export function fileIcon(path: string): string | null {
  const d = data.value;
  if (!d) return null;
  const name = (path.split("/").pop() ?? path).toLowerCase();
  const pick = (dark: string | undefined, lightVariant: string | undefined) =>
    (light.value && lightVariant) || dark;
  let icon = pick(d.names[name], d.lightNames[name]);
  const parts = name.split(".");
  for (let i = 1; !icon && i < parts.length; i++) {
    const ext = parts.slice(i).join(".");
    icon = pick(d.exts[ext], d.lightExts[ext]);
  }
  return `/file-icons/${icon ?? d.file}.svg`;
}
