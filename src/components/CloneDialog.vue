<script setup lang="ts">
// Clone from the signed-in accounts' repository lists or from a pasted URL, with progress.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { LockIcon, GitForkIcon } from "lucide-vue-next";
import type { AddedRepo, CloneProgress, Profile, RemoteRepo } from "../api";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";
import FolderField from "./FolderField.vue";
import AvatarImg from "./AvatarImg.vue";

const props = defineProps<{ defaultParent: string }>();
const emit = defineEmits<{ close: []; done: [added: AddedRepo] }>();

const tab = ref<"github" | "url">("github");
const parent = ref(props.defaultParent);
const folder = ref("");
const url = ref("");
const login = ref("");
const profiles = ref<Profile[]>([]);
const accounts = computed(() => [...new Set(profiles.value.map((p) => p.login).filter(Boolean))]);

const repos = ref<RemoteRepo[]>([]);
const listErrors = ref<string[]>([]);
const loading = ref(false);
const query = ref("");
const selected = ref<RemoteRepo | null>(null);

const busy = ref(false);
const progress = ref<CloneProgress | null>(null);
const error = ref<string | null>(null);
let unlisten: UnlistenFn | null = null;

onMounted(async () => {
  try {
    profiles.value = await api.listProfiles();
    login.value = accounts.value[0] ?? "";
  } catch (e) {
    error.value = errorText(e);
  }
  if (!accounts.value.length) {
    tab.value = "url";
    return;
  }
  loading.value = true;
  try {
    const list = await api.remoteRepos();
    repos.value = list.repos;
    listErrors.value = list.errors;
  } catch (e) {
    listErrors.value = [errorText(e)];
  } finally {
    loading.value = false;
  }
});
onBeforeUnmount(() => unlisten?.());

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  const list = q
    ? repos.value.filter((r) => r.fullName.toLowerCase().includes(q) || r.description.toLowerCase().includes(q))
    : repos.value;
  return list.slice(0, 200);
});

/** Folder name for a URL: the last path segment without .git. */
const folderFor = (u: string) =>
  u
    .trim()
    .replace(/[\\/]+$/, "")
    .split(/[\\/:]/)
    .pop()
    ?.replace(/\.git$/, "") ?? "";

function pick(r: RemoteRepo) {
  selected.value = r;
  folder.value = r.fullName.split("/")[1];
}

// Typing a URL suggests the folder until the folder is edited by hand.
let autoFolder = "";
watch(url, (u) => {
  if (tab.value !== "url") return;
  if (!folder.value || folder.value === autoFolder) folder.value = autoFolder = folderFor(u);
});

const source = computed(() =>
  tab.value === "github"
    ? selected.value && { url: selected.value.cloneUrl, login: selected.value.account }
    : url.value.trim() && { url: url.value.trim(), login: login.value || null },
);
const sep = computed(() => (parent.value.includes("\\") ? "\\" : "/"));
const target = computed(() => `${parent.value.replace(/[\\/]+$/, "")}${sep.value}${folder.value.trim()}`);

async function submit() {
  const s = source.value;
  if (busy.value || !s) return;
  busy.value = true;
  error.value = null;
  progress.value = { phase: "Connecting", percent: 0, overall: 0 };
  try {
    unlisten ??= await listen<CloneProgress>("clone-progress", (e) => (progress.value = e.payload));
    emit("done", await api.cloneRepo(s.url, parent.value, folder.value, s.login));
  } catch (e) {
    error.value = errorText(e);
    progress.value = null;
  } finally {
    busy.value = false;
  }
}

const age = (iso: string) => {
  if (!iso) return "";
  const days = Math.floor((Date.now() - Date.parse(iso)) / 86400000);
  return days < 1 ? "today" : days < 30 ? `${days}d ago` : days < 365 ? `${Math.floor(days / 30)}mo ago` : `${Math.floor(days / 365)}y ago`;
};
</script>

<template>
  <DialogShell title="Clone a repository" :busy="busy" :error="error" :width="37.5" @close="emit('close')">
    <form id="clone-form" @submit.prevent="submit">
      <div class="tabs" role="tablist">
        <button
          type="button"
          role="tab"
          :class="{ active: tab === 'github' }"
          :disabled="busy || !accounts.length"
          :title="accounts.length ? '' : 'Add a GitHub account in Settings > Accounts to list its repositories'"
          @click="tab = 'github'"
        >
          From GitHub
        </button>
        <button type="button" role="tab" :class="{ active: tab === 'url' }" :disabled="busy" @click="tab = 'url'">URL</button>
      </div>

      <template v-if="tab === 'github'">
        <input v-model="query" type="text" class="search" placeholder="Search repositories" :disabled="busy" spellcheck="false" />
        <div class="list" role="listbox">
          <div v-if="loading" class="none muted">Loading repositories of {{ accounts.join(", ") }}...</div>
          <template v-else>
            <div
              v-for="r in filtered"
              :key="r.fullName"
              class="repo"
              role="option"
              :aria-selected="selected?.fullName === r.fullName"
              :class="{ selected: selected?.fullName === r.fullName }"
              @click="!busy && pick(r)"
              @dblclick="!busy && (pick(r), submit())"
            >
              <span class="repo-name">
                {{ r.fullName }}
                <LockIcon v-if="r.private" :size="12" class="muted" aria-label="Private" />
                <GitForkIcon v-if="r.fork" :size="12" class="muted" aria-label="Fork" />
              </span>
              <span class="when muted">{{ age(r.pushedAt) }}</span>
              <span v-if="r.description" class="desc muted">{{ r.description }}</span>
              <span v-if="accounts.length > 1" class="via muted"><AvatarImg :login="r.account" :size="0.75" /> {{ r.account }}</span>
            </div>
            <div v-if="!filtered.length" class="none muted">{{ query ? "No repository matches." : "No repositories." }}</div>
          </template>
        </div>
        <p v-for="e in listErrors" :key="e" class="problem">{{ e }}</p>
      </template>

      <template v-else>
        <label class="field">
          <span class="muted">Repository URL</span>
          <input v-model="url" type="text" placeholder="https://github.com/owner/name.git" spellcheck="false" :disabled="busy" />
        </label>
        <label class="field">
          <span class="muted">Sign in as</span>
          <select v-model="login" :disabled="busy">
            <option value="">Whatever Git Credential Manager picks</option>
            <option v-for="a in accounts" :key="a" :value="a">{{ a }}</option>
          </select>
        </label>
      </template>

      <FolderField v-model="parent" label="Clone into" picker-title="Folder to clone into" :disabled="busy" />
      <label class="field">
        <span class="muted">Folder name</span>
        <input v-model="folder" type="text" spellcheck="false" :disabled="busy" />
        <span v-if="folder.trim()" class="hint muted mono">{{ target }}</span>
      </label>

      <div v-if="progress" class="progress">
        <div class="bar"><div :style="{ width: `${progress.overall}%` }" /></div>
        <span class="muted small">{{ progress.phase }} {{ progress.percent ? `${progress.percent}%` : "" }}</span>
      </div>
      <p v-else-if="source" class="command">git clone --progress {{ source.url }} {{ folder.trim() }}</p>
    </form>
    <template #note>The profile of the account used is applied to the clone.</template>
    <template #footer>
      <button type="button" :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" type="submit" form="clone-form" :disabled="busy || !source || !folder.trim()">
        {{ busy ? "Cloning..." : "Clone" }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.tabs {
  display: flex;
  gap: 0.25rem;
  margin-bottom: 0.625rem;
}

.tabs button.active {
  background: var(--bg-hover);
  font-weight: 600;
}

.search {
  width: 100%;
  box-sizing: border-box;
  margin-bottom: 0.375rem;
}

.list {
  height: 13.75rem;
  overflow: auto;
  margin-bottom: 0.625rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.repo {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 0 0.5rem;
  padding: 0.3125rem 0.625rem;
  cursor: default;
}

.repo + .repo {
  border-top: 0.0625rem solid var(--border);
}

.repo:hover {
  background: var(--bg-hover);
}

.repo.selected {
  background: var(--accent-subtle, var(--bg-hover));
  box-shadow: inset 0.125rem 0 0 var(--accent);
}

.repo-name {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  font-weight: 500;
}

.when,
.via {
  font-size: 0.6875rem;
  text-align: right;
}

.via {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.1875rem;
  grid-column: 2;
}

.desc {
  grid-column: 1;
  font-size: 0.75rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.none {
  padding: 0.625rem;
}

.progress {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.bar {
  height: 0.375rem;
  border-radius: 0.1875rem;
  background: var(--bg-hover);
  overflow: hidden;
}

.bar div {
  height: 100%;
  background: var(--accent);
  transition: width 0.2s;
}

.small {
  font-size: 0.75rem;
}

.mono {
  font-family: var(--mono);
  overflow-wrap: anywhere;
}
</style>
