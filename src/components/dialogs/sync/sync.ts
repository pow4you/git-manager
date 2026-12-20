import { computed, reactive, ref, watch } from "vue";
import type { Divergence } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useReposStore } from "@/stores/repos";
import { dialogContext } from "../shared/dialogContext";
import { errorText } from "@/format";

/** Pull or Update from: how the branches differ, expected conflicts, and merge or rebase. */
function create(request: DialogRequest<"sync">) {
  const dialogs = useDialogsStore();
  const operations = useOperationsStore();
  const repos = useReposStore();

  const mode = request.mode;
  const bases = request.bases ?? [];
  const d = ref<Divergence>(request.info);
  const base = ref(request.info.other);
  const loading = ref(false);
  const error = ref<string | null>(null);

  // Another base for "Update from": compare again.
  watch(base, async (b) => {
    const path = repos.current?.path;
    if (b === d.value.other || !path) return;
    loading.value = true;
    error.value = null;
    try {
      d.value = await api.updateCheck(path, b);
    } catch (e) {
      error.value = errorText(e);
    } finally {
      loading.value = false;
    }
  });

  const title = computed(() =>
    mode === "pull"
      ? t("dialogs.sync.titlePull", { other: d.value.other, branch: d.value.branch })
      : t("dialogs.sync.titleUpdate", { branch: d.value.branch }),
  );
  const summary = computed(() => {
    const x = d.value;
    if (x.behind === 0) return t("dialogs.sync.upToDate", { branch: x.branch, other: x.other });
    const theirs = t("dialogs.sync.theirs", { other: x.other, branch: x.branch }, x.behind);
    return x.ahead ? t("dialogs.sync.both", { theirs, branch: x.branch }, x.ahead) : t("dialogs.sync.theirsOnly", { theirs });
  });

  const close = () => dialogs.close(request);
  function choose(how: "merge" | "rebase") {
    close();
    operations.sync(mode, how, d.value.other);
  }

  return reactive({ mode, bases, d, base, loading, error, title, summary, close, choose });
}

const context = dialogContext<ReturnType<typeof create>>("sync");
export const provideSync = (request: DialogRequest<"sync">) => context.provide(create(request));
export const useSync = context.use;
