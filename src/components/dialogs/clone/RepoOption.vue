<script setup lang="ts">
// Element: one repository: name, private and fork marks, last push, description, and the account
// it comes from when there are several. A click picks it; a double click clones it.
import { computed } from "vue";
import { GitForkIcon, LockIcon } from "lucide-vue-next";
import type { RemoteRepo } from "@/api";
import { t } from "@/i18n";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import { age, useClone } from "./clone";

const props = defineProps<{ repo: RemoteRepo }>();
const c = useClone();
const selected = computed(() => c.selected?.fullName === props.repo.fullName);

function clone() {
  c.pick(props.repo);
  void c.submit();
}
</script>

<template>
  <div
    class="repo"
    role="option"
    :aria-selected="selected"
    :class="{ selected }"
    @click="!c.busy && c.pick(repo)"
    @dblclick="!c.busy && clone()"
  >
    <span class="repo-name">
      {{ repo.fullName }}
      <LockIcon v-if="repo.private" :size="12" class="muted" :aria-label="t('dialogs.clone.private')" />
      <GitForkIcon v-if="repo.fork" :size="12" class="muted" :aria-label="t('dialogs.clone.fork')" />
    </span>
    <span class="when muted">{{ age(repo.pushedAt) }}</span>
    <span v-if="repo.description" class="desc muted">{{ repo.description }}</span>
    <span v-if="c.accounts.length > 1" class="via muted"><AvatarImg :login="repo.account" :host="repo.host" :size="0.75" /> {{ repo.account }}</span>
  </div>
</template>

<style scoped>
.repo {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 0 var(--s8);
  padding: var(--s5) var(--s8);
  cursor: default;
}

.repo + .repo {
  border-top: 0.0625rem solid var(--border);
}

.repo:hover {
  background: var(--bg-hover);
}

.repo.selected {
  background: var(--accent-subtle, var(--bg-hover));
  box-shadow: inset 0.125rem 0 0 var(--accent);
}

.repo-name {
  display: inline-flex;
  align-items: center;
  gap: var(--s5);
  font-weight: 500;
}

.when,
.via {
  font-size: var(--fs-xs);
  text-align: right;
}

.via {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--s3);
  grid-column: 2;
}

.desc {
  grid-column: 1;
  font-size: var(--fs-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
