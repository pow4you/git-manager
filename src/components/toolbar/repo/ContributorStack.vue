<script setup lang="ts">
// Element: a repository's contributors: the pictures of the first three, overlapping, and how many
// more there are. The names are in the tooltip.
import { computed } from "vue";
import type { Contributor } from "@/gateway/repositories";
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";

const props = defineProps<{ people: Contributor[]; count: number }>();

const more = computed(() => props.count - props.people.length);
const title = computed(() => {
  const names = props.people.map((p) => p.name).join(", ");
  return more.value > 0 ? t("toolbar.repo.contributorsMore", { names, count: more.value }) : t("toolbar.repo.contributors", { names });
});
</script>

<template>
  <span class="inline-flex items-center" :title="title">
    <AvatarImg
      v-for="(p, i) in people"
      :key="p.email"
      class="ring-1 ring-bg"
      :class="i > 0 && '-ml-5'"
      :login="p.login"
      :host="p.host"
      :label="p.name"
      :size="1"
    />
    <span v-if="more > 0" class="pl-3 text-10 text-muted">+{{ more }}</span>
  </span>
</template>
