<script setup lang="ts">
// Merge or rebase, for a pull whose branch and upstream have diverged, and for "Update from
// main". Expected conflicts come from `git merge-tree` before anything runs.
import { computed, ref, watch } from "vue";
import type { Divergence } from "@/api";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import DialogShell from "@/components/ui/DialogShell.vue";

const props = defineProps<{ request: DialogRequest<"sync"> }>();
const t = useT();
const dialogs = useDialogsStore();
const operations = useOperationsStore();
const repos = useReposStore();
const settings = useSettingsStore();

const d = ref<Divergence>(props.request.info);
const base = ref(props.request.info.other);
const loading = ref(false);
const error = ref<string | null>(null);

// Another base for "Update from": compare again.
watch(base, async (b) => {
  if (b === d.value.other || !repos.current) return;
  loading.value = true;
  error.value = null;
  try {
    d.value = await api.updateCheck(repos.current.path, b);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});

const title = computed(() =>
  props.request.mode === "pull"
    ? t("dialogs.sync.titlePull", { other: d.value.other, branch: d.value.branch })
    : t("dialogs.sync.titleUpdate", { branch: d.value.branch }),
);
const summary = computed(() => {
  const x = d.value;
  if (x.behind === 0) return t("dialogs.sync.upToDate", { branch: x.branch, other: x.other });
  const theirs = t("dialogs.sync.theirs", { other: x.other, branch: x.branch }, x.behind);
  return x.ahead ? t("dialogs.sync.both", { theirs, branch: x.branch }, x.ahead) : t("dialogs.sync.theirsOnly", { theirs });
});

const close = () => dialogs.close(props.request);
function choose(how: "merge" | "rebase") {
  close();
  operations.sync(props.request.mode, how, d.value.other);
}
</script>

<template>
  <DialogShell :title="title" :error="error" :width="32.5" @close="close">
    <label v-if="request.mode === 'update' && request.bases?.length" class="field">
      <span class="muted">{{ t("dialogs.sync.from") }}</span>
      <select v-model="base" :disabled="loading">
        <option v-for="b in request.bases" :key="b" :value="b">{{ b }}</option>
      </select>
    </label>
    <p>{{ loading ? t("dialogs.sync.comparing") : summary }}</p>
    <div v-if="!loading && d.conflicts.length" class="warning">
      <p>{{ t("dialogs.sync.conflicts", { ide: settings.ideName }, d.conflicts.length) }}</p>
      <ul class="files">
        <li v-for="f in d.conflicts" :key="f" class="mono">{{ f }}</li>
      </ul>
    </div>
    <dl v-if="!loading && d.behind" class="choices">
      <dt>{{ t("dialogs.sync.merge") }}</dt>
      <dd>
        {{ t("dialogs.sync.mergeExplained", { other: d.other }) }}
        <span class="command">git merge {{ request.mode === "update" ? "--no-ff " : "" }}{{ d.other }}</span>
      </dd>
      <dt>{{ t("dialogs.sync.rebase") }}</dt>
      <dd>
        {{ t("dialogs.sync.rebaseExplained", { branch: d.branch, other: d.other }, d.ahead) }}
        <span class="command">git rebase {{ d.other }}</span>
      </dd>
    </dl>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <button @click="close">{{ t("common.cancel") }}</button>
      <button :disabled="loading || !d.behind" @click="choose('rebase')">{{ t("dialogs.sync.rebase") }}</button>
      <button class="primary" :disabled="loading || !d.behind" @click="choose('merge')">{{ t("dialogs.sync.merge") }}</button>
    </template>
  </DialogShell>
</template>

<style scoped>
.files {
  margin: 0;
  padding-left: 1.125rem;
}

.choices {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 0.5rem 0.75rem;
  margin: 0.5rem 0 0;
}

.choices dt {
  font-weight: 600;
}

.choices dd {
  display: grid;
  gap: 0.125rem;
  margin: 0;
}
</style>
