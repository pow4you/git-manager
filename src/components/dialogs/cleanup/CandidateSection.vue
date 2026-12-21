<script setup lang="ts">
// Box: one kind of branches (local or remote), with All and None. A row: picked or not, its name,
// why (merged, into which parent branch, or stale), its last commit.
import type { Candidate } from "@/api";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import BranchList from "./BranchList.vue";
import { targetKey, useCleanup } from "./cleanup";
import ListHead from "./ListHead.vue";
import { relativeTime } from "@/format";

defineProps<{ title: string; list: Candidate[] }>();
const c = useCleanup();
</script>

<template>
  <section>
    <ListHead :title="title">
      <Button variant="link" class="text-12 font-normal" @click="c.setAll(list, true)">{{ t("dialogs.cleanup.all") }}</Button>
      <Button variant="link" class="text-12 font-normal" @click="c.setAll(list, false)">{{ t("dialogs.cleanup.none") }}</Button>
    </ListHead>
    <BranchList>
      <li v-for="x in list" :key="targetKey(x.target)" @click="c.toggle(x)">
        <input type="checkbox" :checked="c.isSelected(x)" @click.stop="c.toggle(x)" />
        <span class="flex-1 min-w-0 truncate">{{ x.name }}</span>
        <span class="inline-flex items-center px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill whitespace-nowrap align-middle bg-bg-hover text-muted">{{ x.mergedParent ? t("dialogs.cleanup.reason.mergedInto", { branch: x.mergedParent }) : t(`dialogs.cleanup.reason.${x.reason}`) }}</span>
        <span class="w-[6.875rem] text-right text-12 text-muted">{{ relativeTime(x.lastCommit) }}</span>
      </li>
    </BranchList>
  </section>
</template>
