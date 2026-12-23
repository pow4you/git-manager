<script setup lang="ts">
// Box: a place on the Absorb board: a commit (hash, subject, author when it is someone else's work
// that can be rewritten) or what stays staged, with its blocks. Blocks are dropped on it, but not
// on a merge.
import type { AbsorbTarget } from "@/api";
import type { DropDetail } from "@/drag";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import AbsorbCard from "./AbsorbCard.vue";
import { STAGED, useAbsorb } from "./absorb";

const props = defineProps<{ commit?: AbsorbTarget }>();
const a = useAbsorb();
const place = () => props.commit?.hash ?? STAGED;

function onDrop(e: Event) {
  a.move((e as CustomEvent<DropDetail>).detail.payload.id, place());
}
</script>

<template>
  <li
    class="place grid gap-5 py-5 px-8 [&+&]:border-t border-border"
    :class="{ 'bg-bg-subtle': !commit }"
    :data-accept="commit?.merge ? undefined : 'absorb-card'"
    :data-hint-absorb-card="commit ? t('dialogs.absorb.into', { subject: commit.subject }) : t('dialogs.absorb.leaveStaged')"
    @gm-drop="onDrop"
  >
    <div class="flex items-baseline gap-8 min-w-0">
      <template v-if="commit">
        <span class="font-mono text-12 text-muted">{{ shortSha(commit.hash) }}</span>
        <span class="flex-1 min-w-0 truncate" :class="a.unitsAt(commit.hash).length ? 'font-semibold' : 'text-muted'" :title="commit.subject">{{ commit.subject }}</span>
        <span v-if="commit.merge" class="text-12 text-muted">{{ t("dialogs.absorb.merge") }}</span>
        <span v-else-if="a.allow.authors" class="text-12 text-muted">{{ commit.author }}</span>
      </template>
      <span v-else class="font-semibold">{{ t("dialogs.absorb.staysStaged") }}</span>
    </div>
    <p v-if="!commit && !a.unitsAt(STAGED).length" class="m-0 text-12 text-muted">{{ t("dialogs.absorb.nothingLeft") }}</p>
    <AbsorbCard v-for="u in a.unitsAt(place())" :key="u.id" :unit="u" :place="place()" />
  </li>
</template>
