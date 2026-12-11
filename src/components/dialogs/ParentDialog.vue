<script setup lang="ts">
// Put a branch under a parent branch (or back at the top). Only the grouping changes: no
// commits move.
import { computed, ref } from "vue";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import DialogShell from "@/components/ui/DialogShell.vue";

const props = defineProps<{ request: DialogRequest<"parent"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repo = useRepoStore();
const repos = useReposStore();

const branch = props.request.branch;
/** Local branch to its parent branch. */
const parents = computed(() => repo.branchInfo?.parents ?? {});
const current = parents.value[branch] ?? "";
const parent = ref(current);
const busy = ref(false);
const error = ref<string | null>(null);

/** Everything under the branch, which cannot become its parent. */
const below = computed(() => {
  const out = new Set<string>([branch]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const [c, p] of Object.entries(parents.value))
      if (out.has(p) && !out.has(c)) {
        out.add(c);
        grew = true;
      }
  }
  return out;
});
const options = computed(() => repo.localBranches.filter((b) => !below.value.has(b)));

const close = () => dialogs.close(props.request);
async function submit() {
  if (!repos.current) return;
  busy.value = true;
  error.value = null;
  try {
    await api.setBranchParent(repos.current.path, branch, parent.value || null);
    close();
    useNoticesStore().say(
      parent.value ? t("dialogs.parent.nowUnder", { branch, parent: parent.value }) : t("dialogs.parent.backAtTop", { branch }),
    );
    void repo.refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell :title="t('dialogs.parent.title', { branch })" :busy="busy" :error="error" @close="close">
    <label class="field">
      <span class="muted">{{ t("dialogs.parent.parent") }}</span>
      <select v-model="parent" :disabled="busy">
        <option value="">{{ t("dialogs.parent.none") }}</option>
        <option v-for="b in options" :key="b" :value="b">{{ b }}</option>
      </select>
    </label>
    <p class="muted">{{ t("dialogs.parent.explained", { branch }) }}</p>
    <p class="command">git config branch.{{ branch }}.gm-parent {{ parent || "--unset" }}</p>
    <template #footer>
      <button :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
      <button class="primary" :disabled="busy || parent === current" @click="submit">{{ t("common.save") }}</button>
    </template>
  </DialogShell>
</template>
