<script setup lang="ts">
// Box: shown while no repository is open: add one, start one, or clone one. Without git, says so
// first, with Install Git (or its download page) and Check again.
import { DownloadIcon, RefreshCwIcon } from "@lucide/vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { t } from "@/i18n";
import { useUpdatesStore } from "@/stores/updates";
import Button from "@/components/ui/Button.vue";
import AddExistingButton from "@/components/toolbar/repo/AddExistingButton.vue";
import CloneRepoButton from "@/components/toolbar/repo/CloneRepoButton.vue";
import NewRepoButton from "@/components/toolbar/repo/NewRepoButton.vue";

const updates = useUpdatesStore();
</script>

<template>
  <main class="flex-1 flex flex-col items-center justify-center gap-8">
    <h1 class="m-0 text-26">{{ t("app.welcome.title") }}</h1>
    <div v-if="updates.noGit" role="alert" class="flex flex-col items-center gap-8 max-w-[32rem] py-8 px-13 text-center border border-danger rounded-8">
      <p class="m-0">{{ t("app.welcome.noGit") }}</p>
      <span class="flex gap-5">
        <Button
          v-if="updates.git?.canInstall"
          variant="primary"
          :disabled="!!updates.installing"
          @click="updates.install('git')"
        >
          <DownloadIcon :size="14" aria-hidden="true" />
          {{ updates.installing ? t("settings.updates.installing") : t("app.welcome.installGit") }}
        </Button>
        <Button v-else variant="primary" @click="openUrl('https://git-scm.com/downloads')"><DownloadIcon :size="14" aria-hidden="true" />{{ t("app.welcome.getGit") }}</Button>
        <Button :disabled="updates.checking || !!updates.installing" @click="updates.check()"><RefreshCwIcon :size="14" aria-hidden="true" />{{ t("app.welcome.checkAgain") }}</Button>
      </span>
      <p v-if="updates.installing" class="m-0 text-12 text-muted">{{ t("settings.updates.installingNote") }}</p>
      <p v-else-if="updates.message?.error" class="m-0 text-12 text-danger select-text">{{ updates.message.text }}</p>
    </div>
    <p class="text-muted">{{ t("app.welcome.text") }}</p>
    <div class="flex gap-5">
      <AddExistingButton :variant="updates.noGit ? undefined : 'primary'" />
      <NewRepoButton />
      <CloneRepoButton />
    </div>
  </main>
</template>
