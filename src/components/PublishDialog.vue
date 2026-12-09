<script setup lang="ts">
// Publish a local repository: create it on GitHub, add it as a remote, push the current branch.
// The last step repeats what will be created, visibility first, before anything is sent.
import { computed, onMounted, ref, watch } from "vue";
import type { Profile, PublishInfo } from "../api";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";
import AvatarImg from "./AvatarImg.vue";

const props = defineProps<{ repo: string; login: string | null }>();
const emit = defineEmits<{ close: []; done: [result: { message: string; url: string }] }>();

const profiles = ref<Profile[]>([]);
const accounts = computed(() => [...new Set(profiles.value.map((p) => p.login).filter(Boolean))]);
const account = ref("");
const info = ref<PublishInfo | null>(null);
const owner = ref("");
const name = ref("");
const description = ref("");
const isPrivate = ref(true);
const confirming = ref(false);
const loading = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);

onMounted(async () => {
  try {
    profiles.value = await api.listProfiles();
  } catch (e) {
    error.value = errorText(e);
  }
  account.value = props.login && accounts.value.includes(props.login) ? props.login : accounts.value[0] ?? "";
  if (!account.value) error.value = "Add a GitHub account in Settings > Accounts first.";
});

watch(account, async (login) => {
  if (!login) return;
  loading.value = true;
  error.value = null;
  try {
    info.value = await api.publishInfo(props.repo, login);
    owner.value = login;
    if (!name.value) name.value = info.value.name;
  } catch (e) {
    error.value = errorText(e);
    info.value = null;
  } finally {
    loading.value = false;
  }
});

const nameProblem = computed(() => {
  const n = name.value.trim();
  if (!n) return null;
  return /^[A-Za-z0-9._-]+$/.test(n) ? null : "Use letters, digits, '-', '_' and '.'.";
});
const ready = computed(() => !!info.value && !!name.value.trim() && !nameProblem.value && !loading.value);
const full = computed(() => `${owner.value}/${name.value.trim()}`);

async function submit() {
  if (!ready.value || busy.value) return;
  if (!confirming.value) {
    confirming.value = true;
    return;
  }
  busy.value = true;
  error.value = null;
  try {
    emit("done", await api.publishRepo(props.repo, account.value, owner.value, name.value, description.value, isPrivate.value));
  } catch (e) {
    error.value = errorText(e);
    confirming.value = false;
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell title="Publish to GitHub" :busy="busy" :error="error" :width="32.5" @close="emit('close')">
    <form id="publish-form" @submit.prevent="submit">
      <template v-if="!confirming">
        <label class="field">
          <span class="muted">Account</span>
          <span class="row">
            <AvatarImg :login="account" :size="1.25" />
            <select v-model="account" :disabled="busy || !accounts.length">
              <option v-for="a in accounts" :key="a" :value="a">{{ a }}</option>
            </select>
          </span>
        </label>
        <label class="field">
          <span class="muted">Owner</span>
          <select v-model="owner" :disabled="busy || !info">
            <option v-for="o in info?.owners ?? []" :key="o" :value="o">{{ o }}{{ o === account ? " (you)" : "" }}</option>
          </select>
        </label>
        <label class="field">
          <span class="muted">Repository name</span>
          <input v-model="name" type="text" spellcheck="false" :disabled="busy || !info" />
          <span v-if="nameProblem" class="problem">{{ nameProblem }}</span>
        </label>
        <label class="field">
          <span class="muted">Description (optional)</span>
          <input v-model="description" type="text" :disabled="busy || !info" />
        </label>
        <label class="check">
          <input v-model="isPrivate" type="checkbox" :disabled="busy || !info" />
          Private: only you and the people you invite can see it
        </label>
      </template>
      <template v-else>
        <p v-if="isPrivate">
          Create the <strong>private</strong> repository <strong>{{ full }}</strong>. Only you and the people you invite
          can see it.
        </p>
        <div v-else class="warning">
          <p>
            Create the <strong>public</strong> repository <strong>{{ full }}</strong>. Anyone on the internet can see its
            code and its whole history, including every commit's author name and email.
          </p>
        </div>
        <p>Then add it as the remote {{ info?.remote }} and push {{ info?.branch }}.</p>
      </template>
      <p v-if="info" class="command">
        POST {{ owner === account ? "/user/repos" : `/orgs/${owner}/repos` }}, git remote add {{ info.remote }}, git config
        --local credential.https://github.com.username {{ account }}, git push --set-upstream {{ info.remote }} {{ info.branch }}
      </p>
    </form>
    <template #footer>
      <button v-if="confirming" type="button" :disabled="busy" @click="confirming = false">Back</button>
      <button v-else type="button" :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" type="submit" form="publish-form" :disabled="!ready || busy">
        {{
          busy
            ? "Publishing..."
            : confirming
              ? `Create ${isPrivate ? "private" : "public"} repository`
              : "Continue"
        }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.row select {
  flex: 1;
}
</style>
