<script setup lang="ts">
// Box: "from tag [v1.2]", with the tag to choose.
import HeadSelect from "../shared/HeadSelect.vue";
import { useRelease } from "./release";
import SelectOption from "@/components/ui/SelectOption.vue";

const rel = useRelease();
</script>

<template>
  <i18n-t keypath="dialogs.release.fromTag" tag="label">
    <template #tag>
      <HeadSelect v-model="rel.tag" :disabled="rel.busy">
        <SelectOption v-for="x in rel.choices" :key="x" :value="x">{{ x }}</SelectOption>
      </HeadSelect>
    </template>
  </i18n-t>
</template>
