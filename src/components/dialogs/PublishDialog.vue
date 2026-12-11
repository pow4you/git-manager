<script setup lang="ts">
// Publish a local repository: create it on GitHub, add it as a remote, push the current branch.
// The last step repeats what will be created, visibility first, before anything is sent.
import { computed, onMounted, ref, watch } from "vue";
import type { Profile, PublishInfo } from "@/api";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import DialogShell from "@/components/ui/DialogShell.vue";
import AvatarImg from "@/components/ui/AvatarImg.vue";

const props = defineProps<{ request: DialogRequest<"publish"> }>();
const t = useT();
const dialogs = useDialogsStore();
const github = useGithubStore();
const repoPath = useReposStore().current?.path ?? "";
const close = () => dialogs.close(props.request);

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
  const login = github.identity?.login.value ?? null;
  account.value = login && accounts.value.includes(login) ? login : accounts.value[0] ?? "";
  if (!account.value) error.value = t("dialogs.publish.noAccount");
});

watch(account, async (login) => {
  if (!login) return;
  loading.value = true;
  error.value = null;
  try {
    info.value = await api.publishInfo(repoPath, login);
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
  return /^[A-Za-z0-9._-]+$/.test(n) ? null : t("dialogs.publish.badName");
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
    const result = await api.publishRepo(repoPath, account.value, owner.value, name.value, description.value, isPrivate.value);
    close();
    useNoticesStore().say(result.message, { url: result.url });
    await useRepoStore().refresh();
    await github.load();
  } catch (e) {
    error.value = errorText(e);
    confirming.value = false;
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell :title="t('dialogs.publish.title')" :busy="busy" :error="error" :width="32.5" @close="close">
    <form id="publish-form" @submit.prevent="submit">
      <template v-if="!confirming">
        <label class="field">
          <span class="muted">{{ t("dialogs.publish.account") }}</span>
          <span class="row">
            <AvatarImg :login="account" :size="1.25" />
            <select v-model="account" :disabled="busy || !accounts.length">
              <option v-for="a in accounts" :key="a" :value="a">{{ a }}</option>
            </select>
          </span>
        </label>
        <label class="field">
          <span class="muted">{{ t("dialogs.publish.owner") }}</span>
          <select v-model="owner" :disabled="busy || !info">
            <option v-for="o in info?.owners ?? []" :key="o" :value="o">{{ o === account ? t("dialogs.publish.you", { owner: o }) : o }}</option>
          </select>
        </label>
        <label class="field">
          <span class="muted">{{ t("dialogs.publish.name") }}</span>
          <input v-model="name" type="text" spellcheck="false" :disabled="busy || !info" />
          <span v-if="nameProblem" class="problem">{{ nameProblem }}</span>
        </label>
        <label class="field">
          <span class="muted">{{ t("dialogs.publish.description") }}</span>
          <input v-model="description" type="text" :disabled="busy || !info" />
        </label>
        <label class="check">
          <input v-model="isPrivate" type="checkbox" :disabled="busy || !info" />
          {{ t("dialogs.publish.private") }}
        </label>
      </template>
      <template v-else>
        <i18n-t v-if="isPrivate" keypath="dialogs.publish.confirmPrivate" tag="p">
          <template #visibility><strong>{{ t("dialogs.publish.visibilityPrivate") }}</strong></template>
          <template #name><strong>{{ full }}</strong></template>
        </i18n-t>
        <div v-else class="warning">
          <i18n-t keypath="dialogs.publish.confirmPublic" tag="p">
            <template #visibility><strong>{{ t("dialogs.publish.visibilityPublic") }}</strong></template>
            <template #name><strong>{{ full }}</strong></template>
          </i18n-t>
        </div>
        <p>{{ t("dialogs.publish.then", { remote: info?.remote ?? "", branch: info?.branch ?? "" }) }}</p>
      </template>
      <p v-if="info" class="command">
        POST {{ owner === account ? "/user/repos" : `/orgs/${owner}/repos` }}, git remote add {{ info.remote }}, git config
        --local credential.https://github.com.username {{ account }}, git push --set-upstream {{ info.remote }} {{ info.branch }}
      </p>
    </form>
    <template #footer>
      <button v-if="confirming" type="button" :disabled="busy" @click="confirming = false">{{ t("dialogs.publish.back") }}</button>
      <button v-else type="button" :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
      <button class="primary" type="submit" form="publish-form" :disabled="!ready || busy">
        {{
          busy
            ? t("dialogs.publish.publishing")
            : confirming
              ? t(isPrivate ? "dialogs.publish.createPrivate" : "dialogs.publish.createPublic")
              : t("dialogs.publish.continue")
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
