<script setup lang="ts">
// Element: the chosen IDE is no longer where it was found.
import type { IdeChoice } from "@/api";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingNote from "../fields/SettingNote.vue";

const props = defineProps<{ choice: IdeChoice | null }>();
const form = useSettingsFormStore();
</script>

<template>
  <SettingNote v-if="form.missing(props.choice)" error>{{
    t("settings.ide.missing", { name: props.choice?.name ?? "", path: props.choice?.path ?? "" })
  }}</SettingNote>
</template>
