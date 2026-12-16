<script setup lang="ts">
// Box: shown while no repository is open: add one, start one, or clone one.
import { t } from "@/i18n";
import AddExistingButton from "@/components/toolbar/repo/AddExistingButton.vue";
import CloneRepoButton from "@/components/toolbar/repo/CloneRepoButton.vue";
import NewRepoButton from "@/components/toolbar/repo/NewRepoButton.vue";
</script>

<template>
  <main class="welcome">
    <h1>{{ t("app.welcome.title") }}</h1>
    <p class="muted">{{ t("app.welcome.text") }}</p>
    <div class="actions">
      <AddExistingButton class="primary" />
      <NewRepoButton />
      <CloneRepoButton />
    </div>
  </main>
</template>

<style scoped>
.welcome {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--s8);
}

h1 {
  margin: 0;
  font-size: var(--fs-xl);
}

.actions {
  display: flex;
  gap: var(--s5);
}
</style>
