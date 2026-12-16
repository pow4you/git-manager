<script setup lang="ts">
// Box: "into [target]", with the target to choose.
import HeadSelect from "../shared/HeadSelect.vue";
import { useMerge } from "./merge";
import SelectOption from "@/components/ui/SelectOption.vue";

const m = useMerge();
</script>

<template>
  <i18n-t keypath="dialogs.merge.into" tag="label" class="target">
    <template #target>
      <HeadSelect v-model="m.target" :disabled="m.busy">
        <SelectOption v-for="b in m.targets" :key="b" :value="b">{{ b }}</SelectOption>
      </HeadSelect>
    </template>
  </i18n-t>
</template>
