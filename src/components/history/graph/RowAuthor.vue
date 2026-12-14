<script setup lang="ts">
// Element: the author column of a graph row: a small round picture (initials while it loads, when
// there is none, or with pictures off) and the name.
import AvatarImg from "@/components/ui/AvatarImg.vue";
import { useAuthorsStore } from "@/stores/authors";

defineProps<{ author: string; email: string }>();
const authors = useAuthorsStore();
</script>

<template>
  <div class="author muted" :title="email">
    <AvatarImg v-if="author" :login="authors.loginOf(email)" :label="author" :size="1" />
    <span class="name">{{ author }}</span>
  </div>
</template>

<style scoped>
.author {
  flex: none;
  width: var(--col-author);
  padding: 0 var(--s8);
  display: flex;
  align-items: center;
  gap: var(--s5);
  min-width: 0;
}

.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
