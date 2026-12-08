<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type { Identity, Profile } from "../api";
import { api, errorText } from "../api";

const props = defineProps<{ repo: string; repoName: string; identity: Identity | null }>();
const emit = defineEmits<{ close: []; changed: [identity: Identity] }>();

const profiles = ref<Profile[]>([]);
const editing = ref<Profile | null>(null);
const busy = ref(false);
const error = ref<string | null>(null);
const info = ref<string | null>(null);

onMounted(async () => {
  try {
    profiles.value = await api.listProfiles();
    if (!profiles.value.length) startNew();
  } catch (e) {
    error.value = errorText(e);
  }
});

function startNew() {
  // Prefill from what the repo uses now, so the first profile is one click away.
  const id = props.identity;
  editing.value = {
    id: "",
    label: "",
    name: id?.name.value ?? "",
    email: id?.email.value ?? "",
    login: id?.login.value ?? "",
  };
}

async function run(action: () => Promise<void>) {
  busy.value = true;
  error.value = null;
  info.value = null;
  try {
    await action();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

const save = () =>
  run(async () => {
    profiles.value = await api.saveProfile(editing.value!);
    editing.value = null;
    emit("changed", await api.repoIdentity(props.repo));
  });

const remove = (p: Profile) =>
  run(async () => {
    profiles.value = await api.deleteProfile(p.id);
    emit("changed", await api.repoIdentity(props.repo));
  });

const use = (p: Profile) =>
  run(async () => {
    emit("changed", await api.useProfile(props.repo, p.id));
    info.value = `${props.repoName} now commits as ${p.name} <${p.email}>${p.login ? ` and uses the GitHub account ${p.login}` : ""}.`;
  });

const signIn = () =>
  run(async () => {
    await api.githubSignIn(props.repo);
    info.value = `Signed in again as ${props.identity?.login.value}.`;
  });

const scopeText = (scope: string | null) =>
  scope === "local" ? "this repo" : scope === "global" ? "all repos (global)" : scope ?? "";

const rows = computed(() => {
  const id = props.identity;
  if (!id) return [];
  return [
    { label: "Name", s: id.name },
    { label: "Email", s: id.email },
    { label: "GitHub account", s: id.login },
  ];
});
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" aria-label="Accounts">
      <header>
        <h2>Accounts</h2>
        <p class="muted">
          A profile sets the commit name and email for one repository and picks the GitHub account Git Credential
          Manager uses for pushing and for pull requests. It is written to the repo's own git config.
        </p>
      </header>

      <div class="body">
        <section v-if="identity" class="current">
          <h3>{{ repoName }} uses</h3>
          <dl>
            <template v-for="r in rows" :key="r.label">
              <dt>{{ r.label }}</dt>
              <dd>
                <span v-if="r.s.value">{{ r.s.value }}</span>
                <span v-else class="muted">not set</span>
                <span v-if="r.s.scope" class="muted scope"> from {{ scopeText(r.s.scope) }}</span>
              </dd>
            </template>
          </dl>
          <button
            v-if="identity.login.value"
            :disabled="busy"
            title="Remove the stored GitHub sign-in for this account from Git Credential Manager and sign in again (git credential reject, then fill)"
            @click="signIn"
          >
            Sign in again
          </button>
        </section>

        <section>
          <h3>Profiles</h3>
          <ul class="profiles">
            <li v-for="p in profiles" :key="p.id" :class="{ active: identity?.profile === p.id }">
              <div class="who">
                <strong>{{ p.label }}</strong>
                <span class="muted">{{ p.name }} &lt;{{ p.email }}&gt;</span>
                <span class="muted">{{ p.login ? `GitHub: ${p.login}` : "No GitHub account" }}</span>
              </div>
              <span v-if="identity?.profile === p.id" class="badge local">in use</span>
              <button
                v-else
                class="primary"
                :disabled="busy"
                :title="`git config --local user.name / user.email / credential.https://github.com.username`"
                @click="use(p)"
              >
                Use for {{ repoName }}
              </button>
              <button :disabled="busy" @click="editing = { ...p }">Edit</button>
              <button :disabled="busy" @click="remove(p)">Delete</button>
            </li>
            <li v-if="!profiles.length" class="muted">No profiles yet.</li>
          </ul>
          <button v-if="!editing" :disabled="busy" @click="startNew">Add profile</button>
        </section>

        <form v-if="editing" class="edit" @submit.prevent="save">
          <h3>{{ editing.id ? "Edit profile" : "New profile" }}</h3>
          <label>Label <input v-model="editing.label" placeholder="Work" /></label>
          <label>Name for commits <input v-model="editing.name" /></label>
          <label>Email for commits <input v-model="editing.email" type="email" /></label>
          <label>
            GitHub login
            <input v-model="editing.login" placeholder="Leave empty for name and email only" spellcheck="false" />
          </label>
          <div class="edit-actions">
            <button type="button" :disabled="busy" @click="editing = null">Cancel</button>
            <button type="submit" class="primary" :disabled="busy">Save profile</button>
          </div>
        </form>
      </div>

      <p v-if="info" class="info">{{ info }}</p>
      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <button :disabled="busy" @click="emit('close')">Close</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: rgb(0 0 0 / 0.3);
}

.dialog {
  display: flex;
  flex-direction: column;
  width: min(640px, 94vw);
  max-height: 88vh;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: 0 16px 48px rgb(0 0 0 / 0.25);
}

header {
  padding: 16px 20px 4px;
}

h2 {
  margin: 0 0 4px;
  font-size: 16px;
}

header p {
  margin: 0;
}

h3 {
  margin: 14px 0 6px;
  font-size: 13px;
}

.body {
  overflow: auto;
  padding: 0 20px 12px;
}

dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 2px 12px;
  margin: 0 0 8px;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  user-select: text;
}

.scope {
  font-size: 12px;
}

.profiles {
  list-style: none;
  margin: 0 0 8px;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.profiles li {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 10px;
}

.profiles li + li {
  border-top: 1px solid var(--border);
}

.profiles li.active {
  background: var(--bg-subtle);
}

.who {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.who span {
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.edit {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 4px 12px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.edit label {
  display: grid;
  grid-template-columns: 140px 1fr;
  align-items: center;
  gap: 8px;
}

.edit input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 4px 8px;
  user-select: text;
}

.edit-actions {
  display: flex;
  justify-content: flex-end;
  gap: 6px;
}

.info,
.error {
  margin: 0;
  padding: 0 20px 8px;
  white-space: pre-wrap;
  user-select: text;
}

.error {
  color: var(--danger);
}

footer {
  display: flex;
  justify-content: flex-end;
  padding: 12px 20px;
  border-top: 1px solid var(--border);
}
</style>
