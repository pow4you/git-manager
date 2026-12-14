<script setup lang="ts">
// Element: "+" in the Releases header: a release from a tag, notes drafted from its commits.
import { t } from "@/i18n";
import { useForgeWorkStore } from "@/stores/forgeWork";
import AddButton from "@/components/ui/AddButton.vue";

const work = useForgeWorkStore();
</script>

<template>
  <AddButton :title="t('forge.newRelease')" :label="t('forge.newReleaseLabel')" @click="work.newRelease()" />
</template>
