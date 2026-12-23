<script setup lang="ts">
// Box: the label and value rows under the commit message. A click on the hash copies the full one;
// a click on a parent selects it in the graph, one on the change ID opens its history.
import { watch } from "vue";
import type { CommitDetail } from "@/api";
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";
import MetaRow from "@/components/ui/MetaRow.vue";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useHistoryVM } from "@/viewmodels/history";
import { formatDate, shortSha } from "@/format";


const props = defineProps<{ commit: CommitDetail }>();
const forge = useForgeVM();
const history = useHistoryVM();
const dialogs = useDialogsStore();
watch(
  () => props.commit,
  (c) => forge.wantAuthors([{ hash: c.hash, email: c.email }]),
  { immediate: true },
);

function copyHash() {
  void navigator.clipboard?.writeText(props.commit.hash);
}
</script>

<template>
  <dl class="grid grid-cols-[auto_1fr] gap-x-13 gap-y-2 m-0">
    <MetaRow :label="t('history.detail.author')" :title="commit.email">
      <span class="inline-flex items-center gap-8">
        <AvatarImg v-bind="forge.pictureOf(commit.email)" :label="commit.author" :size="1.5" />
        {{ commit.author }}
      </span>
    </MetaRow>
    <MetaRow :label="t('history.detail.date')">{{ formatDate(commit.time) }}</MetaRow>
    <MetaRow v-if="commit.committer !== commit.author" :label="t('history.detail.committer')">
      {{ commit.committer }}
    </MetaRow>
    <MetaRow :label="t('history.detail.commit')">
      <Button variant="link" class="font-mono text-12" :title="t('history.detail.copyHash')" @click="copyHash">
        {{ shortSha(commit.hash) }}
      </Button>
    </MetaRow>
    <MetaRow v-if="history.changes.current" :label="t('history.detail.change')">
      <Button variant="link" class="font-mono text-12" :title="t('history.detail.changeTitle')" @click="dialogs.open('changeHistory', { hash: commit.hash })">
        {{ history.changes.current.id.slice(0, 8) }}
      </Button>
      <span v-if="history.changes.current.versions > 1" class="ml-8 text-12 text-muted">
        {{ t("history.detail.version", { number: history.changes.current.number, n: history.changes.current.versions }) }}
      </span>
      <span v-if="history.changes.current.diverged" class="ml-8 text-12 text-warn">{{ t("history.detail.diverged") }}</span>
    </MetaRow>
    <MetaRow :label="t('history.detail.parent', commit.parents.length > 1 ? 2 : 1)">
      <span v-if="commit.parents.length === 0" class="text-muted">{{ t("history.detail.noParent") }}</span>
      <Button
        v-for="(p, i) in commit.parents"
        :key="p"
        variant="link"
        class="font-mono text-12"
        :class="i > 0 && 'ml-8'"
        :title="t('history.detail.goToParent')"
        @click="history.selectAndReveal(p)"
      >
        {{ shortSha(p) }}
      </Button>
    </MetaRow>
  </dl>
</template>
