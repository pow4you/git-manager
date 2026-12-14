<script setup lang="ts">
// Element: the open pull or merge request of a branch, with its author's avatar; a click opens it.
import { computed } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { prOf } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useRepoStore } from "@/stores/repo";
import AvatarImg from "@/components/ui/AvatarImg.vue";

const props = defineProps<{ branch: Branch }>();
const github = useGithubStore();
const repo = useRepoStore();

const pr = computed(() => prOf(props.branch, repo.branchInfo, github.status));
const title = computed(() => {
  const p = pr.value;
  if (!p) return "";
  const params = { number: p.number, title: p.title, author: p.author, sign: github.words.sign };
  return p.draft ? t("sidebar.prDraft", params) : t("sidebar.pr", params);
});
</script>

<template>
  <a v-if="pr" class="pr" :class="{ draft: pr.draft }" :title="title" @click.stop="github.open(pr.url)"
    ><AvatarImg :login="pr.author" :host="github.status?.repo?.host" :size="0.75" />{{ github.words.sign }}{{ pr.number }}</a
  >
</template>

<style scoped>
.pr {
  display: inline-flex;
  align-items: center;
  gap: var(--s3);
  font-size: var(--fs-xs);
  color: var(--accent);
  cursor: pointer;
  font-variant-numeric: tabular-nums;
}

.pr.draft {
  color: var(--text-muted);
}

.pr:hover {
  text-decoration: underline;
}
</style>
