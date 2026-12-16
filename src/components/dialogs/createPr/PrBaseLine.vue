<script setup lang="ts">
// Box: "into [base] on owner/repo", with the base to choose.
import HeadSelect from "../shared/HeadSelect.vue";
import { useCreatePr } from "./createPr";
import SelectOption from "@/components/ui/SelectOption.vue";

const pr = useCreatePr();
</script>

<template>
  <i18n-t keypath="dialogs.createPr.into" tag="label" class="base">
    <template #base>
      <HeadSelect v-model="pr.base" :disabled="pr.busy">
        <SelectOption v-for="b in pr.bases" :key="b" :value="b">{{ b }}</SelectOption>
      </HeadSelect>
    </template>
    <template #repo><span class="mono">{{ pr.repoName }}</span></template>
  </i18n-t>
</template>
