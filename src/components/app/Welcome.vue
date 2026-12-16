<script setup lang="ts">
// Box: shown while no repository is open: add one, start one, or clone one.
import { t } from "@/i18n";
import AddExistingButton from "@/components/toolbar/repo/AddExistingButton.vue";
import CloneRepoButton from "@/components/toolbar/repo/CloneRepoButton.vue";
import NewRepoButton from "@/components/toolbar/repo/NewRepoButton.vue";
</script>

<template>
  <main class="flex-1 flex flex-col items-center justify-center gap-8">
    <h1 class="m-0 text-26">{{ t("app.welcome.title") }}</h1>
    <p class="text-muted">{{ t("app.welcome.text") }}</p>
    <div class="flex gap-5">
      <AddExistingButton variant="primary" />
      <NewRepoButton />
      <CloneRepoButton />
    </div>
  </main>
</template>

