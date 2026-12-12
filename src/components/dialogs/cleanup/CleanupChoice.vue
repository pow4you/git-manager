<script setup lang="ts">
// Box: the branches to choose from, local and remote, and the commands for the chosen ones.
import { t } from "@/i18n";
import CandidateSection from "./CandidateSection.vue";
import { useCleanup } from "./cleanup";
import DeleteCommands from "./DeleteCommands.vue";

const c = useCleanup();
</script>

<template>
  <div v-if="c.loading" class="muted">{{ t("dialogs.cleanup.looking") }}</div>
  <template v-else>
    <div v-if="c.candidates.length === 0" class="muted">{{ t("dialogs.cleanup.nothing") }}</div>
    <CandidateSection v-if="c.local.length" :title="t('dialogs.cleanup.local')" :list="c.local" />
    <CandidateSection v-if="c.remote.length" :title="t('dialogs.cleanup.remote')" :list="c.remote" />
    <DeleteCommands v-if="c.commands.length" />
  </template>
</template>
