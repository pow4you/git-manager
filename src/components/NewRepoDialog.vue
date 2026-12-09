<script setup lang="ts">
// New local repository: git init -b main, optional .gitignore and README, and a first commit.
import { computed, onMounted, ref } from "vue";
import type { AddedRepo, Profile } from "../api";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";
import FolderField from "./FolderField.vue";

const props = defineProps<{ defaultParent: string; defaultProfile: string | null }>();
const emit = defineEmits<{ close: []; done: [added: AddedRepo] }>();

const parent = ref(props.defaultParent);
const name = ref("");
const gitignore = ref("");
const readme = ref(true);
const profile = ref<string>("");
const profiles = ref<Profile[]>([]);
const templates = ref<string[]>([]);
const templateError = ref<string | null>(null);
const busy = ref(false);
const error = ref<string | null>(null);
const nameInput = ref<HTMLInputElement | null>(null);

onMounted(async () => {
  nameInput.value?.focus();
  try {
    profiles.value = await api.listProfiles();
    profile.value = props.defaultProfile ?? profiles.value[0]?.id ?? "";
  } catch (e) {
    error.value = errorText(e);
  }
  try {
    templates.value = await api.gitignoreTemplates();
  } catch (e) {
    templateError.value = errorText(e);
  }
});

const sep = computed(() => (parent.value.includes("\\") ? "\\" : "/"));
const target = computed(() => `${parent.value.replace(/[\\/]+$/, "")}${sep.value}${name.value.trim()}`);
const nameProblem = computed(() => {
  const n = name.value.trim();
  if (!n) return null;
  if (/[<>:"/\\|?*]/.test(n) || n === "." || n === ".." || n.endsWith(".")) return `"${n}" cannot be a folder name.`;
  return null;
});
const chosen = computed(() => profiles.value.find((p) => p.id === profile.value) ?? null);

async function submit() {
  if (busy.value || !name.value.trim() || nameProblem.value) return;
  busy.value = true;
  error.value = null;
  try {
    emit("done", await api.createRepo(parent.value, name.value, gitignore.value || null, readme.value, profile.value || null));
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell title="New repository" :busy="busy" :error="error" :width="32.5" @close="emit('close')">
    <form id="new-repo-form" @submit.prevent="submit">
      <FolderField v-model="parent" label="Create in" picker-title="Folder for the new repository" :disabled="busy" />
      <label class="field">
        <span class="muted">Name</span>
        <input ref="nameInput" v-model="name" type="text" spellcheck="false" placeholder="my-project" :disabled="busy" />
        <span v-if="nameProblem" class="problem">{{ nameProblem }}</span>
        <span v-else-if="name.trim()" class="hint muted mono">{{ target }}</span>
      </label>
      <label class="field">
        <span class="muted">.gitignore</span>
        <select v-model="gitignore" :disabled="busy || !templates.length">
          <option value="">None</option>
          <option v-for="t in templates" :key="t" :value="t">{{ t }}</option>
        </select>
        <span v-if="templateError" class="hint muted">GitHub's templates could not be loaded: {{ templateError }}</span>
      </label>
      <label class="check">
        <input v-model="readme" type="checkbox" :disabled="busy" />
        Add a README
      </label>
      <label class="field profile">
        <span class="muted">Commit as</span>
        <select v-model="profile" :disabled="busy">
          <option value="">The global git identity</option>
          <option v-for="p in profiles" :key="p.id" :value="p.id">{{ p.label }}: {{ p.name }} &lt;{{ p.email }}&gt;</option>
        </select>
      </label>
      <p class="command">
        git init -b main{{ chosen ? `, profile ${chosen.label}` : "" }}{{ gitignore ? `, .gitignore (${gitignore})` : "" }}{{
          readme ? ", README.md" : ""
        }}, git commit -m "Initial commit"
      </p>
    </form>
    <template #note>It is added to the repository list.</template>
    <template #footer>
      <button type="button" :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" type="submit" form="new-repo-form" :disabled="busy || !name.trim() || !!nameProblem">
        {{ busy ? "Creating..." : "Create" }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.profile {
  margin-top: 0.625rem;
}

.mono {
  font-family: var(--mono);
  overflow-wrap: anywhere;
}
</style>
