import { computed, onMounted, reactive, ref } from "vue";
import type { PatchChanges, PatchPair } from "@/api";
import { errorText } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { dialogContext } from "../shared/dialogContext";

const KINDS = ["same", "changed", "gone", "new"] as const;

/** What changed in the patches: the newest operation's old and new commits, compared. */
function create(request: DialogRequest<"patches">) {
  const dialogs = useDialogsStore();
  const repoPath = useRepositoriesVM().current?.path ?? "";
  const found = ref<PatchChanges | null>(null);
  const loading = ref(true);
  const error = ref<string | null>(null);

  onMounted(async () => {
    try {
      found.value = await useRewriteVM().patchChanges(repoPath);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  const pairs = computed<PatchPair[]>(() => found.value?.pairs ?? []);
  const summary = computed(() => {
    const count = (kind: PatchPair["change"]) => pairs.value.filter((p) => p.change === kind).length;
    const all = pairs.value.length;
    if (count("same") === all) return t("dialogs.patches.allSame", all);
    const list = KINDS.filter(count).map((kind) => t(`dialogs.patches.${kind}`, { n: count(kind) }));
    return t("dialogs.patches.summary", { list: list.join(", ") });
  });

  const close = () => dialogs.close(request);
  return reactive({ found, loading, error, pairs, summary, close });
}

const context = dialogContext<ReturnType<typeof create>>("patches");
export const providePatches = (request: DialogRequest<"patches">) => context.provide(create(request));
