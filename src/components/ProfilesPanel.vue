<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { Identity, Profile } from "../api";
import { api, errorText } from "../api";
import AvatarImg from "@/components/ui/AvatarImg.vue";

const props = defineProps<{ repo: string; repoName: string; identity: Identity | null }>();
const emit = defineEmits<{ changed: [identity: Identity]; dirty: [dirty: boolean] }>();

const profiles = ref<Profile[]>([]);
const editing = ref<Profile | null>(null);
/** The profile as it was when editing started; edits differ from it until saved or cancelled. */
const original = ref<string>("");
const dirty = computed(() => !!editing.value && JSON.stringify(editing.value) !== original.value);
watch(dirty, (d) => emit("dirty", d));

function edit(p: Profile | null) {
  editing.value = p ? { ...p } : null;
  original.value = p ? JSON.stringify(p) : "";
}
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
  edit({
    id: "",
    label: "",
    name: id?.name.value ?? "",
    email: id?.email.value ?? "",
    login: id?.login.value ?? "",
  });
}

async function run(action: () => Promise<void>): Promise<boolean> {
  busy.value = true;
  error.value = null;
  info.value = null;
  try {
    await action();
    return true;
  } catch (e) {
    error.value = errorText(e);
    return false;
  } finally {
    busy.value = false;
  }
}

const save = () =>
  run(async () => {
    profiles.value = await api.saveProfile(editing.value!);
    edit(null);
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

// ----- Add GitHub account -----

const signingIn = ref(false);
const showSignIn = ref(false);
const loginHint = ref("");
/** Email addresses offered for the profile being made from a new account. */
const emailChoices = ref<string[]>([]);

async function addAccount() {
  signingIn.value = true;
  error.value = null;
  info.value = null;
  try {
    const a = await api.addGithubAccount(loginHint.value);
    showSignIn.value = false;
    loginHint.value = "";
    const existing = profiles.value.find((p) => p.login.toLowerCase() === a.login.toLowerCase());
    if (existing) {
      info.value = `Signed in as ${a.login}. The profile "${existing.label}" already uses this account.`;
      return;
    }
    edit(null);
    editing.value = { id: "", label: a.login, name: a.name, email: a.noreply, login: a.login };
    emailChoices.value = [a.noreply, ...a.emails];
    info.value = `Signed in as ${a.login}. Check the new profile below and save it. The suggested email is the account's noreply address, which keeps your own address out of commits.`;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    signingIn.value = false;
  }
}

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

defineExpose({ save: () => (dirty.value ? save() : Promise.resolve(true)), discard: () => edit(null) });
</script>

<template>
  <div class="panel">
      <header>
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
              <AvatarImg :login="p.login || null" :label="p.label" :size="1.75" />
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
              <button :disabled="busy" @click="edit(p)">Edit</button>
              <button :disabled="busy" @click="remove(p)">Delete</button>
            </li>
            <li v-if="!profiles.length" class="muted">No profiles yet.</li>
          </ul>
          <div v-if="!showSignIn" class="add-actions">
            <button
              :disabled="busy || signingIn"
              title="Sign in to a GitHub account through Git Credential Manager and make a profile for it"
              @click="showSignIn = true"
            >
              Add GitHub account...
            </button>
            <button v-if="!editing" :disabled="busy || signingIn" @click="startNew">Add profile without signing in</button>
          </div>
          <form v-else class="edit" @submit.prevent="addAccount">
            <h3>Add GitHub account</h3>
            <p class="muted">
              Git Credential Manager opens its own sign-in window and keeps the token; this app stores none. Enter the
              login to sign in to that account, or leave it empty to choose in Git Credential Manager.
            </p>
            <label>
              GitHub login
              <input v-model="loginHint" placeholder="Optional" spellcheck="false" :disabled="signingIn" />
            </label>
            <p v-if="signingIn" class="muted">Waiting for the sign-in in Git Credential Manager...</p>
            <div class="edit-actions">
              <button type="button" :disabled="signingIn" @click="showSignIn = false">Cancel</button>
              <button type="submit" class="primary" :disabled="signingIn">Sign in</button>
            </div>
          </form>
        </section>

        <form v-if="editing" class="edit" @submit.prevent="save">
          <h3>{{ editing.id ? "Edit profile" : "New profile" }}</h3>
          <label>Label <input v-model="editing.label" placeholder="Work" /></label>
          <label>Name for commits <input v-model="editing.name" /></label>
          <label>
            Email for commits
            <input v-model="editing.email" type="email" list="profile-emails" />
            <datalist id="profile-emails">
              <option v-for="e in emailChoices" :key="e" :value="e" />
            </datalist>
          </label>
          <label>
            GitHub login
            <input v-model="editing.login" placeholder="Leave empty for name and email only" spellcheck="false" />
          </label>
          <div class="edit-actions">
            <button type="button" :disabled="busy" @click="edit(null)">Cancel</button>
            <button type="submit" class="primary" :disabled="busy">Save profile</button>
          </div>
        </form>
      </div>

      <p v-if="info" class="info">{{ info }}</p>
      <p v-if="error" class="error">{{ error }}</p>
  </div>
</template>

<style scoped>


header {
  padding: 0 0 0.25rem;
}


header p {
  margin: 0;
}

h3 {
  margin: 0.875rem 0 0.375rem;
  font-size: 0.8125rem;
}

.body {
  padding: 0 0 0.75rem;
}

dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 0.125rem 0.75rem;
  margin: 0 0 0.5rem;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  user-select: text;
}

.scope {
  font-size: 0.75rem;
}

.profiles {
  list-style: none;
  margin: 0 0 0.5rem;
  padding: 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.profiles li {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.5rem 0.625rem;
}

.profiles li + li {
  border-top: 0.0625rem solid var(--border);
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
  font-size: 0.75rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.edit {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.25rem 0.75rem 0.75rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.edit label {
  display: grid;
  grid-template-columns: 8.75rem 1fr;
  align-items: center;
  gap: 0.5rem;
}

.edit input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.25rem 0.5rem;
  user-select: text;
}

.edit p {
  margin: 0;
}

.add-actions {
  display: flex;
  gap: 0.375rem;
}

.edit-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.375rem;
}

.info,
.error {
  margin: 0;
  padding: 0 0 0.5rem;
  white-space: pre-wrap;
  user-select: text;
}

.error {
  color: var(--danger);
}

</style>
