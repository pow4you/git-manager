<script setup lang="ts">
// Element: what happens to a commit: keep, reword, squash into the previous one, split or drop.
import { t } from "@/i18n";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { ACTIONS, type ReshapeRow, useReshape } from "./reshape";

defineProps<{ row: ReshapeRow }>();
const r = useReshape();
</script>

<template>
  <Select v-model="row.action" class="w-[10.5rem] py-2 px-5" :disabled="r.busy">
    <SelectOption v-for="a in ACTIONS" :key="a" :value="a">{{ t(`dialogs.reshape.actions.${a}`) }}</SelectOption>
  </Select>
</template>
