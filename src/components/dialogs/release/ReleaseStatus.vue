<script setup lang="ts">
// Element: what the release is made of: the commits since the previous tag, whether the tag still
// has to be pushed (after the draft is saved, on GitHub), and whether it is kept as a draft or
// public at once.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useRelease } from "./release";

const rel = useRelease();
const github = useGithubStore();
</script>

<template>
  <p v-if="rel.loading" class="status muted">{{ t("dialogs.release.checking") }}</p>
  <p v-else-if="rel.hasRelease" class="status warn">{{ t("dialogs.release.exists", { tag: rel.tag }) }}</p>
  <template v-else-if="rel.draft">
    <p class="status muted">
      {{
        rel.draft.previous
          ? t("dialogs.release.since", { previous: rel.draft.previous }, rel.draft.commits)
          : t("dialogs.release.all", rel.draft.commits)
      }}
      <i18n-t
        v-if="!rel.draft.onRemote"
        :keypath="rel.drafts ? 'dialogs.release.notOnRemoteDraft' : 'dialogs.release.notOnRemote'"
        tag="span"
      >
        <template #tag>{{ rel.tag }}</template>
        <template #remote>{{ rel.draft.remote }}</template>
        <template #command><span class="mono">git push {{ rel.draft.remote }} refs/tags/{{ rel.tag }}</span></template>
      </i18n-t>
    </p>
    <p class="status muted">
      {{ rel.drafts ? t("dialogs.release.asDraft", { ...github.words }) : t("dialogs.release.public", { ...github.words }) }}
    </p>
  </template>
</template>

<style scoped>
.status {
  margin: var(--s8) 0 0;
}

.warn {
  color: var(--danger);
}
</style>
