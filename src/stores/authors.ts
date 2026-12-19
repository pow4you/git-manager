import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { api } from "@/api";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";
import { newest } from "@/newest";

/** How long to wait after scrolling before asking for the logins of the rows in view. */
const DELAY = 300;

/**
 * GitHub logins of commit authors, for their pictures. Asked for the rows in view only, once per
 * address; the backend keeps what it found per repository on disk.
 */
export const useAuthorsStore = defineStore("authors", () => {
  const repos = useReposStore();
  const settings = useSettingsStore();

  const logins = ref<Record<string, string>>({});
  const asked = new Set<string>();
  /** email -> a commit hash by that author, waiting for the next request. */
  const pending = new Map<string, string>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const token = newest();

  watch(
    () => repos.current?.path,
    () => {
      token.drop();
      logins.value = {};
      asked.clear();
      pending.clear();
    },
  );

  /** Ask for the authors of these commits soon. */
  function want(rows: { hash: string; email: string }[]) {
    if (!settings.values.authorPictures) return;
    for (const r of rows) {
      const email = r.email.toLowerCase();
      if (!email || asked.has(email) || pending.has(email)) continue;
      pending.set(email, r.hash);
    }
    if (pending.size && !timer) timer = setTimeout(flush, DELAY);
  }

  async function flush() {
    timer = undefined;
    const repo = repos.current?.path;
    if (!repo || !pending.size) return;
    const rows = [...pending].map(([email, hash]) => [hash, email] as [string, string]);
    for (const [email] of pending) asked.add(email);
    pending.clear();
    const mine = token.still();
    try {
      const found = await api.authorLogins(repo, rows);
      if (mine()) logins.value = { ...logins.value, ...found };
    } catch {
      // No pictures: initials stay.
    }
  }

  /** The author's login, or null (initials) when unknown or pictures are off. */
  function loginOf(email: string): string | null {
    if (!settings.values.authorPictures) return null;
    return logins.value[email.toLowerCase()] ?? null;
  }

  return { want, loginOf };
});
