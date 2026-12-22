<script setup lang="ts">
// Element: commits in a small scrolling list: short hash, subject, author, and a tag for the ones
// something special happens to. Says how many more there are when the list is cut short.
import { shortSha } from "@/format";
import { t } from "@/i18n";

export interface ListedCommit {
  hash: string;
  subject: string;
  author?: string;
  /** What happens to it, with an explanation as tooltip. */
  tag?: string;
  tagTitle?: string;
}
defineProps<{ commits: ListedCommit[]; total?: number }>();
</script>

<template>
  <ol class="list-none m-0 py-3 px-8 max-h-[11rem] overflow-auto border border-border rounded-8">
    <li v-for="c in commits" :key="c.hash" class="flex gap-8 min-w-0">
      <span class="font-mono text-12 text-muted">{{ shortSha(c.hash) }}</span>
      <span class="flex-1 min-w-0 truncate" :class="{ 'text-muted': c.tag }" :title="c.subject">{{ c.subject }}</span>
      <span v-if="c.tag" class="text-12 text-muted whitespace-nowrap" :title="c.tagTitle">{{ c.tag }}</span>
      <span v-else-if="c.author" class="max-w-[8rem] truncate text-12 text-muted" :title="c.author">{{ c.author }}</span>
    </li>
    <li v-if="total && total > commits.length" class="text-12 text-muted">{{ t("dialogs.shared.moreCommits", total - commits.length) }}</li>
  </ol>
</template>
