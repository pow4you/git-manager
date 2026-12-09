<script setup lang="ts">
// Stash the uncommitted changes with a message, optionally with untracked files.
import { computed, onMounted, ref } from "vue";
import type { Stash } from "../api";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";

const props = defineProps<{ repo: string; branch: string | null; hasUntracked: boolean }>();
const emit = defineEmits<{ close: []; done: [stash: Stash] }>();

const message = ref("");
const untracked = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);
const input = ref<HTMLInputElement | null>(null);
onMounted(() => input.value?.focus());

const command = computed(
  () => `git stash push${untracked.value ? " --include-untracked" : ""}${message.value.trim() ? ` -m "${message.value.trim()}"` : ""}`,
);

async function submit() {
  if (busy.value) return;
  busy.value = true;
  error.value = null;
  try {
    emit("done", await api.stashSave(props.repo, message.value, untracked.value));
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell title="Stash changes" :busy="busy" :error="error" @close="emit('close')">
    <form id="stash-form" @submit.prevent="submit">
      <p class="muted">Your uncommitted changes are put aside and the work tree goes back to the last commit.</p>
      <label class="field">
        <span class="muted">Message</span>
        <input
          ref="input"
          v-model="message"
          type="text"
          :placeholder="branch ? `WIP on ${branch}` : 'Work in progress'"
          :disabled="busy"
        />
      </label>
      <label class="check">
        <input v-model="untracked" type="checkbox" :disabled="busy || !hasUntracked" />
        Include new (untracked) files
      </label>
      <p class="command">{{ command }}</p>
    </form>
    <template #footer>
      <button type="button" :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" type="submit" form="stash-form" :disabled="busy">Stash</button>
    </template>
  </DialogShell>
</template>
