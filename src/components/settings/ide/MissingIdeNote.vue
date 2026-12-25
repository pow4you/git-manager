<script setup lang="ts">
// Element: the chosen IDE is no longer where it was found.
import type { IdeChoice } from "@/api";
import { t } from "@/i18n";
import SettingNote from "../fields/SettingNote.vue";
import { useAppVM } from "@/viewmodels/app";

const props = defineProps<{ choice: IdeChoice | null }>();
const form = useAppVM().form;
</script>

<template>
  <SettingNote v-if="form.missing(props.choice)" error class="my-8">{{
    t("settings.ide.missing", { name: props.choice?.name ?? "", path: props.choice?.path ?? "" })
  }}</SettingNote>
</template>
