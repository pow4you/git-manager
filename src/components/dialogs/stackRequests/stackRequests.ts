import { computed, onMounted, reactive, ref } from "vue";
import type { StackRequests } from "@/gateway/stacks";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useStacksVM } from "@/viewmodels/stacks";
import { dialogTask } from "../shared/dialogContext";
import { formCheck } from "../shared/formCheck";
import { t } from "@/i18n";

/** Stacked requests: the ones there are, a title and description for each missing one, and whether
 * they open as drafts and are linked as a stack (GitHub). */
export function useStackRequests(request: DialogRequest<"stackRequests">) {
  const stacks = useStacksVM();
  const found = ref<StackRequests | null>(null);
  const loading = ref(true);
  const opening = ref(false);
  /** Of the new ones, by branch. */
  const texts = ref<Record<string, { title: string; body: string }>>({});
  const draft = ref(false);
  const link = ref(true);
  const { busy, error, run } = dialogTask();

  async function look() {
    loading.value = true;
    await run(async () => {
      found.value = await stacks.requests(request.branch);
      for (const r of found.value.requests) if (!r.number) texts.value[r.branch] ??= { title: r.title, body: r.body };
    });
    loading.value = false;
  }
  onMounted(look);

  const requests = computed(() => found.value?.requests ?? []);
  const missing = computed(() => requests.value.filter((r) => !r.number));
  const canLink = computed(() => found.value?.kind === "github" && requests.value.length > 1);
  const something = computed(() => missing.value.length > 0 || requests.value.some((r) => r.baseNow || r.push) || (canLink.value && link.value));
  const canOpen = computed(
    () => !busy.value && !loading.value && !found.value?.problem && something.value,
  );

  /** By branch: a new request needs a title. */
  const form = formCheck((asked): Record<string, string | false> =>
    Object.fromEntries(missing.value.map((r) => [r.branch, asked && !texts.value[r.branch]?.title.trim() && t("common.needed")])),
  );

  const close = () => useDialogsStore().close(request);
  async function open() {
    if (!canOpen.value || !form.passes()) return;
    opening.value = true;
    const written = missing.value.map((r) => ({ branch: r.branch, ...texts.value[r.branch] }));
    const done = await run(() => stacks.openRequests(request.branch, written, { draft: draft.value, link: canLink.value && link.value }, close));
    opening.value = false;
    // Some may be open by now.
    if (!done) {
      const why = error.value;
      await look();
      error.value ??= why;
    }
  }

  return reactive({ wrong: form.wrong, found, loading, opening, busy, error, texts, draft, link, requests, missing, canLink, canOpen, open, close });
}
