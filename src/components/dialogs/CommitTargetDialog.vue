<script setup lang="ts">
// Move or copy one commit to another local branch.
import { computed, ref } from "vue";
import type { OperationState } from "@/api";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import DialogShell from "@/components/ui/DialogShell.vue";

const props = defineProps<{ request: DialogRequest<"commitTarget"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repo = useRepoStore();
const repos = useReposStore();

const { mode, hash, subject } = props.request;
const current = computed(() => repo.branchInfo?.head ?? null);
// Moving takes the commit off the current branch, so the current branch is not a target.
const targets = computed(() =>
  mode === "move" ? repo.localBranches.filter((b) => b !== current.value) : repo.localBranches,
);
const target = ref(targets.value.find((b) => b !== current.value) ?? targets.value[0] ?? "");
const busy = ref(false);
const error = ref<string | null>(null);
const short = hash.slice(0, 7);

const explanation = computed(() => {
  if (mode === "move")
    return t("dialogs.commitTarget.moveExplained", { subject, target: target.value, current: current.value ?? "" });
  if (target.value === current.value) return t("dialogs.commitTarget.cherryPickExplained", { target: target.value });
  return t("dialogs.commitTarget.copyExplained", { subject, target: target.value });
});
const command = computed(() =>
  mode === "move"
    ? `git merge-tree + git commit-tree onto ${target.value}; git reset --keep (on ${current.value})`
    : target.value === current.value
      ? `git cherry-pick ${short}`
      : `git merge-tree + git commit-tree onto ${target.value}; git update-ref`,
);

const close = () => dialogs.close(props.request);
async function submit() {
  if (!target.value || busy.value || !repos.current) return;
  busy.value = true;
  error.value = null;
  try {
    let message: string;
    let state: OperationState | null = null;
    if (mode === "move") {
      message = await api.moveCommit(repos.current.path, hash, target.value);
    } else {
      state = await api.copyCommit(repos.current.path, hash, target.value);
      message = state.conflicted.length ? "" : t("operations.copiedTo", { target: target.value });
    }
    close();
    useOperationsStore().afterOperation(state);
    useNoticesStore().say(message);
    await repo.refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell
    :title="t(mode === 'move' ? 'dialogs.commitTarget.titleMove' : 'dialogs.commitTarget.titleCopy', { hash: short })"
    :busy="busy"
    :error="error"
    @close="close"
  >
    <p class="muted">{{ subject }}</p>
    <label v-if="targets.length" class="field">
      <span class="muted">{{ t("dialogs.commitTarget.branch") }}</span>
      <select v-model="target" :disabled="busy">
        <option v-for="b in targets" :key="b" :value="b">
          {{ b === current ? t("dialogs.commitTarget.currentBranch", { branch: b }) : b }}
        </option>
      </select>
    </label>
    <p v-else class="warning">{{ t("dialogs.commitTarget.noOtherBranch") }}</p>
    <p v-if="target">{{ explanation }}</p>
    <p v-if="target" class="command">{{ command }}</p>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <button :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
      <button class="primary" :disabled="busy || !target" @click="submit">
        {{
          busy
            ? t("common.working")
            : t(mode === "move" ? "dialogs.commitTarget.moveTo" : "dialogs.commitTarget.copyTo", { target })
        }}
      </button>
    </template>
  </DialogShell>
</template>
