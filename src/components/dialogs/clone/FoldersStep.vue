<script setup lang="ts">
// Box: after a clone of picked folders: which top-level folders to check out, and the command.
import { computed } from "vue";
import { t } from "@/i18n";
import CommandLine from "../shared/CommandLine.vue";
import FolderPicker from "../shared/FolderPicker.vue";
import { useClone } from "./clone";
import CloneProgressBar from "./CloneProgressBar.vue";

const c = useClone();
const command = computed(() => `git sparse-checkout set --cone ${c.picked.join(" ")}`.trim());
</script>

<template>
  <p>{{ t("dialogs.clone.folders.intro", { name: c.added?.entry.name ?? "" }) }}</p>
  <p v-if="!c.folders" class="text-muted">{{ t("dialogs.clone.folders.loading") }}</p>
  <FolderPicker v-else v-model="c.picked" :folders="c.folders" :disabled="c.busy" />
  <CloneProgressBar v-if="c.progress" :progress="c.progress" :phases="['receive', 'checkout']" />
  <CommandLine v-else>{{ command }}</CommandLine>
</template>
