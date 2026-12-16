<script setup lang="ts">
// Box: subject, message body, author, date, hash and parents of one commit, and Reshape from here.
import { computed } from "vue";
import type { CommitDetail } from "@/api";
import { useRepoStore } from "@/stores/repo";
import CommitBody from "./CommitBody.vue";
import CommitMeta from "./CommitMeta.vue";
import CommitSubject from "./CommitSubject.vue";
import ReshapeFromHereButton from "./ReshapeFromHereButton.vue";

const props = defineProps<{ commit: CommitDetail }>();
const repo = useRepoStore();
/** A stash is not history to reshape from. */
const isStash = computed(() => repo.stashes.some((s) => s.hash === props.commit.hash));
</script>

<template>
  <header>
    <CommitSubject :message="commit.message" />
    <CommitBody :message="commit.message" />
    <CommitMeta :commit="commit" />
    <div v-if="!isStash" class="actions">
      <ReshapeFromHereButton :commit="commit" />
    </div>
  </header>
</template>

<style scoped>
header {
  padding: var(--s13) var(--s13) var(--s8);
  border-bottom: 0.0625rem solid var(--border);
}

.actions {
  margin-top: var(--s8);
}
</style>
