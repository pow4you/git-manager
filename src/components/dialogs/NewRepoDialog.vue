<script setup lang="ts">
// New local repository: git init -b main, optional .gitignore and README, and a first commit.
import { computed, onMounted, ref } from "vue";
import type { Profile } from "@/api";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useReposStore } from "@/stores/repos";
import DialogShell from "@/components/ui/DialogShell.vue";
import FolderField from "@/components/ui/FolderField.vue";

const props = defineProps<{ request: DialogRequest<"newRepo"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repos = useReposStore();

const parent = ref(repos.defaultParent);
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
    profile.value = useGithubStore().identity?.profile ?? profiles.value[0]?.id ?? "";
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
  if (/[<>:"/\\|?*]/.test(n) || n === "." || n === ".." || n.endsWith(".")) return t("dialogs.newRepo.badName", { name: n });
  return null;
});
const chosen = computed(() => profiles.value.find((p) => p.id === profile.value) ?? null);

const close = () => dialogs.close(props.request);
async function submit() {
  if (busy.value || !name.value.trim() || nameProblem.value) return;
  busy.value = true;
  error.value = null;
  try {
    const added = await api.createRepo(parent.value, name.value, gitignore.value || null, readme.value, profile.value || null);
    close();
    await repos.created(added, "created");
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell :title="t('dialogs.newRepo.title')" :busy="busy" :error="error" :width="32.5" @close="close">
    <form id="new-repo-form" @submit.prevent="submit">
      <FolderField
        v-model="parent"
        :label="t('dialogs.newRepo.createIn')"
        :picker-title="t('dialogs.newRepo.pickerTitle')"
        :disabled="busy"
      />
      <label class="field">
        <span class="muted">{{ t("dialogs.newRepo.name") }}</span>
        <input ref="nameInput" v-model="name" type="text" spellcheck="false" placeholder="my-project" :disabled="busy" />
        <span v-if="nameProblem" class="problem">{{ nameProblem }}</span>
        <span v-else-if="name.trim()" class="hint muted mono">{{ target }}</span>
      </label>
      <label class="field">
        <span class="muted">{{ t("dialogs.newRepo.gitignore") }}</span>
        <select v-model="gitignore" :disabled="busy || !templates.length">
          <option value="">{{ t("dialogs.newRepo.none") }}</option>
          <option v-for="tpl in templates" :key="tpl" :value="tpl">{{ tpl }}</option>
        </select>
        <span v-if="templateError" class="hint muted">{{ t("dialogs.newRepo.templatesFailed", { error: templateError }) }}</span>
      </label>
      <label class="check">
        <input v-model="readme" type="checkbox" :disabled="busy" />
        {{ t("dialogs.newRepo.readme") }}
      </label>
      <label class="field profile">
        <span class="muted">{{ t("dialogs.newRepo.commitAs") }}</span>
        <select v-model="profile" :disabled="busy">
          <option value="">{{ t("dialogs.newRepo.globalIdentity") }}</option>
          <option v-for="p in profiles" :key="p.id" :value="p.id">{{ p.label }}: {{ p.name }} &lt;{{ p.email }}&gt;</option>
        </select>
      </label>
      <p class="command">
        git init -b main{{ chosen ? `, profile ${chosen.label}` : "" }}{{ gitignore ? `, .gitignore (${gitignore})` : "" }}{{
          readme ? ", README.md" : ""
        }}, git commit -m "Initial commit"
      </p>
    </form>
    <template #note>{{ t("dialogs.newRepo.note") }}</template>
    <template #footer>
      <button type="button" :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
      <button class="primary" type="submit" form="new-repo-form" :disabled="busy || !name.trim() || !!nameProblem">
        {{ busy ? t("dialogs.newRepo.creating") : t("dialogs.newRepo.create") }}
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
