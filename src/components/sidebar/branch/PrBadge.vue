<script setup lang="ts">
// Element: the open pull or merge request of a branch, with its author's avatar; a click opens it.
import { computed } from "vue";
import type { Branch } from "@/gateway/branches";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import AvatarImg from "@/components/ui/AvatarImg.vue";

const props = defineProps<{ branch: Branch }>();
const forge = useForgeVM();

const pr = computed(() => forge.requestOf(props.branch));
const title = computed(() => {
  const p = pr.value;
  if (!p) return "";
  const params = { number: p.number, title: p.title, author: p.author, sign: forge.words.sign };
  return p.draft ? t("sidebar.prDraft", params) : t("sidebar.pr", params);
});
</script>

<template>
  <a
    v-if="pr"
    class="pr inline-flex items-center gap-3 text-10 tabular-nums cursor-pointer hover:underline"
    :class="pr.draft ? 'text-muted' : 'text-accent'"
    :title="title"
    @click.stop="forge.open(pr.url)"
    ><AvatarImg :login="pr.author" :host="forge.status?.repo?.host" :size="0.75" />{{ forge.words.sign }}{{ pr.number }}</a
  >
</template>
