<script setup lang="ts">
// Box: what the last action did, with a link to GitHub or a follow-up action when it has one.
// Hidden while an error is shown.
import { useNoticesStore } from "@/stores/notices";
import DismissButton from "@/components/ui/DismissButton.vue";
import NoticeActionButton from "./NoticeActionButton.vue";
import OpenOnGithubButton from "./OpenOnGithubButton.vue";

const notices = useNoticesStore();
</script>

<template>
  <div v-if="notices.notice && !notices.error" class="notice-bar">
    <span>
      {{ notices.notice }}
      <OpenOnGithubButton />
      <NoticeActionButton />
    </span>
    <DismissButton @click="notices.dismissNotice" />
  </div>
</template>

<style scoped>
.notice-bar {
  display: flex;
  justify-content: space-between;
  gap: var(--s13);
  padding: var(--s5) var(--s13);
  border-bottom: 0.0625rem solid var(--border);
  background: var(--diff-add);
  user-select: text;
}
</style>
