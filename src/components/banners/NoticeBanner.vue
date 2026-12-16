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
  <div v-if="notices.notice && !notices.error" class="flex justify-between gap-13 py-5 px-13 border-b border-border bg-diff-add select-text animate-arrive">
    <span>
      {{ notices.notice }}
      <OpenOnGithubButton />
      <NoticeActionButton class="ml-5" />
    </span>
    <DismissButton @click="notices.dismissNotice" />
  </div>
</template>
