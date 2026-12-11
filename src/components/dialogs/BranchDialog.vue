<script setup lang="ts">
// New branch (from the current branch, any branch, or a commit picked in the graph) and rename.
// The name is checked live with git's own rules; existing names are flagged.
import { computed, onMounted, ref, watch } from "vue";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import DialogShell from "@/components/ui/DialogShell.vue";

const props = defineProps<{ request: DialogRequest<"branch"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repo = useRepoStore();
const repos = useReposStore();

const req = props.request;
/** Rename: the branch's current name. */
const from = req.mode === "rename" ? req.from : "";
/** Create: label for a commit start point, e.g. "abc1234 Add search". */
const commitLabel = req.mode === "create" ? req.commitLabel : undefined;
const path = repos.current?.path ?? "";
const current = computed(() => repo.branchInfo?.head ?? null);
/** Local and remote branch names to start from. */
const branches = computed(() => [...repo.localBranches, ...repo.remoteBranchNames]);

const name = ref(from);
const start = ref((req.mode === "create" ? req.start : undefined) ?? current.value ?? branches.value[0] ?? "HEAD");
const switchTo = ref(true);
const parent = ref((req.mode === "create" ? req.parent : undefined) ?? "");
const isCommit = !!commitLabel;
// A child starts from its parent unless another start was picked.
watch(parent, (p, old) => {
  if (p && !isCommit && (start.value === old || start.value === current.value)) start.value = p;
});
const problem = ref<string | null>(null);
const checking = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);
const input = ref<HTMLInputElement | null>(null);

onMounted(async () => {
  input.value?.focus();
  input.value?.select();
  if (req.mode === "create" && req.subject) {
    // A name from the commit subject, by the repository's naming rule.
    const suggested = await api.branchNameFor(path, req.subject).catch(() => "");
    // Only while nothing was typed yet.
    if (suggested && !name.value) {
      name.value = suggested;
      input.value?.select();
    }
  }
});

// Ask git after a short pause in typing; the newest answer wins.
let timer = 0;
let token = 0;
watch(
  name,
  (value) => {
    clearTimeout(timer);
    checking.value = true;
    const mine = ++token;
    timer = window.setTimeout(async () => {
      const p = await api.branchNameProblem(path, value.trim(), req.mode === "rename" ? from : null).catch(() => null);
      if (mine !== token) return;
      problem.value = value.trim() || req.mode === "rename" ? p : null;
      checking.value = false;
    }, 150);
  },
  { immediate: true },
);

const startOptions = computed(() => {
  const list = branches.value.filter((b) => b !== current.value);
  return current.value ? [current.value, ...list] : list;
});
const unchanged = computed(() => req.mode === "rename" && name.value.trim() === from);
const canSubmit = computed(() => !busy.value && !checking.value && !problem.value && !!name.value.trim() && !unchanged.value);

const command = computed(() => {
  const n = name.value.trim() || "<name>";
  if (req.mode === "rename") return `git branch -m ${from} ${n}`;
  const s = isCommit ? start.value.slice(0, 7) : start.value;
  return switchTo.value ? `git switch -c ${n} ${s}` : `git branch ${n} ${s}`;
});

const close = () => dialogs.close(req);
async function submit() {
  if (!canSubmit.value) return;
  busy.value = true;
  error.value = null;
  try {
    const n = name.value.trim();
    const msg =
      req.mode === "rename"
        ? await api.renameBranch(path, from, n)
        : await api.createBranch(path, n, start.value, switchTo.value, parent.value || null);
    close();
    useNoticesStore().say(msg);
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
    :title="req.mode === 'rename' ? t('dialogs.branch.titleRename', { branch: from }) : t('dialogs.branch.titleNew')"
    :busy="busy"
    :error="error"
    @close="close"
  >
    <form id="branch-form" @submit.prevent="submit">
      <label class="field">
        <span class="muted">{{ t("dialogs.branch.name") }}</span>
        <input ref="input" v-model="name" type="text" spellcheck="false" autocomplete="off" :disabled="busy" />
        <span v-if="problem" class="problem">{{ problem }}</span>
      </label>
      <template v-if="req.mode === 'create'">
        <label class="field">
          <span class="muted">{{ t("dialogs.branch.startFrom") }}</span>
          <select v-model="start" :disabled="busy">
            <option v-if="isCommit" :value="start">{{ t("dialogs.branch.commit", { label: commitLabel ?? "" }) }}</option>
            <option v-for="b in startOptions" :key="b" :value="b">
              {{ b === current ? t("dialogs.branch.currentBranch", { branch: b }) : b }}
            </option>
          </select>
        </label>
        <label v-if="repo.localBranches.length" class="field">
          <span class="muted">{{ t("dialogs.branch.parent") }}</span>
          <select v-model="parent" :disabled="busy" :title="t('dialogs.branch.parentTitle')">
            <option value="">{{ t("dialogs.branch.noParent") }}</option>
            <option v-for="b in repo.localBranches" :key="b" :value="b">{{ b }}</option>
          </select>
        </label>
        <label class="check">
          <input v-model="switchTo" type="checkbox" :disabled="busy" />
          {{ t("dialogs.branch.switchTo") }}
          <span class="muted hint">{{ t("dialogs.branch.switchHint") }}</span>
        </label>
      </template>
      <p class="command">{{ command }}</p>
    </form>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <button type="button" :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
      <button class="primary" type="submit" form="branch-form" :disabled="!canSubmit">
        {{
          req.mode === "rename"
            ? t("dialogs.branch.rename")
            : switchTo
              ? t("dialogs.branch.createAndSwitch")
              : t("dialogs.branch.create")
        }}
      </button>
    </template>
  </DialogShell>
</template>
