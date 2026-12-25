<script setup lang="ts">
// Box: after a clone of picked folders: which top-level folders to check out, and the command.
import { computed } from "vue";
import { t } from "@/i18n";
import CommandLine from "../shared/CommandLine.vue";
import FolderPicker from "../shared/FolderPicker.vue";
import { useClone } from "./clone";
import Skeleton from "@/components/ui/Skeleton.vue";

const c = useClone();
const command = computed(() => `git sparse-checkout set --cone ${c.picked.join(" ")}`.trim());
</script>

<template>
  <p>{{ t("dialogs.clone.folders.intro", { name: c.added?.entry.name ?? "" }) }}</p>
  <Skeleton v-if="!c.folders" :label="t('dialogs.clone.folders.loading')" shape="list" :n="6" />
  <FolderPicker v-else v-model="c.picked" :folders="c.folders" :disabled="c.busy" />
  <CommandLine>{{ command }}</CommandLine>
</template>
