<script setup lang="ts">
// Box: the label and value rows under the commit message.
import { watch } from "vue";
import type { CommitDetail } from "@/api";
import { formatDate } from "@/api";
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import MetaRow from "@/components/ui/MetaRow.vue";
import { useAuthorsStore } from "@/stores/authors";
import CopyHashButton from "./CopyHashButton.vue";
import ParentLinks from "./ParentLinks.vue";

const props = defineProps<{ commit: CommitDetail }>();
const authors = useAuthorsStore();
watch(
  () => props.commit,
  (c) => authors.want([{ hash: c.hash, email: c.email }]),
  { immediate: true },
);
</script>

<template>
  <dl>
    <MetaRow :label="t('history.detail.author')" :title="commit.email">
      <span class="who">
        <AvatarImg :login="authors.loginOf(commit.email)" :label="commit.author" :size="1.5" />
        {{ commit.author }}
      </span>
    </MetaRow>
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
.who {
  display: inline-flex;
  align-items: center;
  gap: var(--s8);
}

dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: var(--s2) var(--s13);
  margin: 0;
}
</style>
