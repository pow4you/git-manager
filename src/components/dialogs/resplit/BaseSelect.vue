<script setup lang="ts">
// Element: the branch the new branches start from; changing it loads the board again.
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <Select class="py-px px-5" :model-value="r.baseRef ?? ''" :disabled="r.busy || r.loading" @update:model-value="r.load">
    <SelectOption v-for="b in r.baseOptions" :key="b" :value="b">{{ r.baseLabel(b) }}</SelectOption>
  </Select>
</template>
