<script setup lang="ts">
// Element: one repository: name, private and fork marks, last push, description, and the account
// it comes from when there are several. A click picks it; a double click clones it.
import { computed } from "vue";
import { GitForkIcon, LockIcon } from "@lucide/vue";
import type { RemoteRepo } from "@/api";
import { isoSecs } from "@/forgeTime";
import { relativeTime } from "@/format";
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import { useClone } from "./clone";

const props = defineProps<{ repo: RemoteRepo }>();
const c = useClone();
const pushed = computed(() => {
  const at = isoSecs(props.repo.pushedAt);
  return at === null ? "" : relativeTime(at);
});
const selected = computed(() => c.selected?.fullName === props.repo.fullName);

function clone() {
  c.pick(props.repo);
  void c.submit();
}
</script>

<template>
  <div
    class="grid grid-cols-[1fr_auto] gap-x-8 gap-y-0 py-5 px-8 cursor-default [&+&]:border-t [&+&]:border-border"
    role="option"
    :aria-selected="selected"
    :class="selected ? 'bg-bg-hover shadow-[inset_0.125rem_0_0_var(--accent)]' : 'hover:bg-bg-hover'"
    @click="!c.busy && c.pick(repo)"
    @dblclick="!c.busy && clone()"
  >
    <span class="inline-flex items-center gap-5 font-medium">
      {{ repo.fullName }}
      <LockIcon v-if="repo.private" :size="12" class="text-muted" :aria-label="t('dialogs.clone.private')" />
      <GitForkIcon v-if="repo.fork" :size="12" class="text-muted" :aria-label="t('dialogs.clone.fork')" />
    </span>
    <span class="text-10 text-right text-muted">{{ pushed }}</span>
    <span v-if="repo.description" class="col-start-1 text-12 truncate text-muted">{{ repo.description }}</span>
    <span v-if="c.accounts.length > 1" class="inline-flex items-center justify-end gap-3 col-start-2 text-10 text-right text-muted"><AvatarImg :login="repo.account" :host="repo.host" :size="0.75" /> {{ repo.account }}</span>
  </div>
</template>
