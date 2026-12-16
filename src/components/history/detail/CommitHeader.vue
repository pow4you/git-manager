<script setup lang="ts">
// Box: subject, message body, author, date, hash and parents of one commit, and Reshape from here.
import { computed } from "vue";
import type { CommitDetail } from "@/api";
import { useRepoStore } from "@/stores/repo";
import CommitMeta from "./CommitMeta.vue";
import ReshapeFromHereButton from "./ReshapeFromHereButton.vue";

const props = defineProps<{ commit: CommitDetail }>();
const repo = useRepoStore();
/** A stash is not history to reshape from. */
const isStash = computed(() => repo.stashes.some((s) => s.hash === props.commit.hash));
const lines = computed(() => props.commit.message.split("\n"));
/** The message after its first line; empty when there is none. */
const body = computed(() => lines.value.slice(1).join("\n").trim());
</script>

<template>
  <header class="pt-13 px-13 pb-8 border-b border-border">
    <h2 class="mt-0 mx-0 mb-5 text-21 leading-[1.25] font-semibold">{{ lines[0] }}</h2>
    <pre
      v-if="body"
      class="mt-0 mx-0 mb-8 font-[family-name:inherit] text-[length:inherit] whitespace-pre-wrap text-muted max-h-[10rem] overflow-auto"
      >{{ body }}</pre
    >
    <CommitMeta :commit="commit" />
    <div v-if="!isStash" class="mt-8">
      <ReshapeFromHereButton :commit="commit" />
    </div>
  </header>
</template>
