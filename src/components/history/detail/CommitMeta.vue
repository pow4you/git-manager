<script setup lang="ts">
// Box: the label and value rows under the commit message.
import type { CommitDetail } from "@/api";
import { formatDate } from "@/api";
import { t } from "@/i18n";
import MetaRow from "@/components/ui/MetaRow.vue";
import CopyHashButton from "./CopyHashButton.vue";
import ParentLinks from "./ParentLinks.vue";

defineProps<{ commit: CommitDetail }>();
</script>

<template>
  <dl>
    <MetaRow :label="t('history.detail.author')" :title="commit.email">{{ commit.author }}</MetaRow>
    <MetaRow :label="t('history.detail.date')">{{ formatDate(commit.time) }}</MetaRow>
    <MetaRow v-if="commit.committer !== commit.author" :label="t('history.detail.committer')">
      {{ commit.committer }}
    </MetaRow>
    <MetaRow :label="t('history.detail.commit')"><CopyHashButton :hash="commit.hash" /></MetaRow>
    <MetaRow :label="t('history.detail.parent', commit.parents.length > 1 ? 2 : 1)">
      <ParentLinks :parents="commit.parents" />
    </MetaRow>
  </dl>
</template>

<style scoped>
dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 0.125rem 0.75rem;
  margin: 0;
}
</style>
