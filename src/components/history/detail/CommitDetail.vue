<script setup lang="ts">
// Box: the right-hand pane of History for a commit. Header on top, its files below.
import { storeToRefs } from "pinia";
import { useHistoryStore } from "@/stores/history";
import CommitDetailEmpty from "./CommitDetailEmpty.vue";
import CommitFiles from "./CommitFiles.vue";
import CommitFilesHead from "./CommitFilesHead.vue";
import CommitHeader from "./CommitHeader.vue";

const { detail } = storeToRefs(useHistoryStore());
</script>

<template>
  <section class="detail">
    <CommitDetailEmpty v-if="!detail" />
    <template v-else>
      <CommitHeader :commit="detail" />
      <CommitFilesHead :commit="detail" />
      <CommitFiles class="files" :commit="detail" />
    </template>
  </section>
</template>

<style scoped>
.detail {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-left: 0.0625rem solid var(--border);
  user-select: text;
}

.files {
  flex: 1;
  min-height: 0;
  padding-bottom: var(--s8);
  user-select: none;
}
</style>
