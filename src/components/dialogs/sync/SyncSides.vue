<script setup lang="ts">
// Box: the commits only this branch has next to the ones only the other side has, with a tag on
// what a rebase leaves out and on changes that both sides have.
import { computed } from "vue";
import type { ListedCommit } from "../shared/CommitList.vue";
import type { SideCommit } from "@/api";
import { t } from "@/i18n";
import CommitList from "../shared/CommitList.vue";
import { useSync } from "./sync";

const s = useSync();

const both = () => ({ tag: t("dialogs.sync.same"), tagTitle: t("dialogs.sync.sameTitle") });
const fates = computed(() => new Map(s.receipt?.commits.map((c) => [c.hash, c.fate])));
const listed = (c: SideCommit): ListedCommit => ({ hash: c.hash, subject: c.subject, author: c.author, ...(c.same && both()) });
const ours = computed(() =>
  (s.story?.ours ?? []).map((c) =>
    fates.value.get(c.hash) === "merge"
      ? { ...listed(c), tag: t("dialogs.receipt.fate.merge"), tagTitle: t("dialogs.receipt.fateTitle.merge") }
      : listed(c),
  ),
);
const theirs = computed(() => (s.story?.theirs ?? []).map(listed));
</script>

<template>
  <div v-if="s.story" class="sides grid grid-cols-2 gap-13 mb-13">
    <section class="min-w-0">
      <h3 class="mt-0 mx-0 mb-5 text-12 font-semibold text-muted">{{ t("dialogs.sync.only", { branch: s.d.branch, n: s.d.ahead }) }}</h3>
      <CommitList :commits="ours" :total="s.d.ahead" />
    </section>
    <section class="min-w-0">
      <h3 class="mt-0 mx-0 mb-5 text-12 font-semibold text-muted">{{ t("dialogs.sync.only", { branch: s.d.other, n: s.d.behind }) }}</h3>
      <CommitList :commits="theirs" :total="s.d.behind" />
    </section>
  </div>
</template>
