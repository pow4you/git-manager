<script setup lang="ts">
// Stash the uncommitted changes with a message, optionally with untracked files.
import { computed, onMounted, ref } from "vue";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import DialogShell from "@/components/ui/DialogShell.vue";

const props = defineProps<{ request: DialogRequest<"stash"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repo = useRepoStore();
const repos = useReposStore();

const message = ref("");
const untracked = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);
const input = ref<HTMLInputElement | null>(null);
onMounted(() => input.value?.focus());

const branch = computed(() => repo.branchInfo?.head ?? null);
const hasUntracked = computed(() => repo.files.some((f) => f.untracked));
const command = computed(
  () => `git stash push${untracked.value ? " --include-untracked" : ""}${message.value.trim() ? ` -m "${message.value.trim()}"` : ""}`,
);

const close = () => dialogs.close(props.request);
async function submit() {
  if (busy.value || !repos.current) return;
  busy.value = true;
  error.value = null;
  try {
    const s = await api.stashSave(repos.current.path, message.value, untracked.value);
    close();
    await useOperationsStore().stashed(s);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell :title="t('dialogs.stash.title')" :busy="busy" :error="error" @close="close">
    <form id="stash-form" @submit.prevent="submit">
      <p class="muted">{{ t("dialogs.stash.explained") }}</p>
      <label class="field">
        <span class="muted">{{ t("dialogs.stash.message") }}</span>
        <input
          ref="input"
          v-model="message"
          type="text"
          :placeholder="branch ? t('dialogs.stash.placeholderBranch', { branch }) : t('dialogs.stash.placeholder')"
          :disabled="busy"
        />
      </label>
      <label class="check">
        <input v-model="untracked" type="checkbox" :disabled="busy || !hasUntracked" />
        {{ t("dialogs.stash.untracked") }}
      </label>
      <p class="command">{{ command }}</p>
    </form>
    <template #footer>
      <button type="button" :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
      <button class="primary" type="submit" form="stash-form" :disabled="busy">{{ t("dialogs.stash.submit") }}</button>
    </template>
  </DialogShell>
</template>
