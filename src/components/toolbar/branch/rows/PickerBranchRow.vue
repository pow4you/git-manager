<script setup lang="ts">
// Box: a branch in the picker: a branch icon or the favourite star, the name (matched letters
// bold), ahead and behind, the upstream muted, and › to the branch menu. The checked-out branch
// is bold.
import { GitBranchIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { Branch } from "@/api";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { useBranchesStore } from "@/stores/branches";
import MatchText from "@/components/ui/MatchText.vue";
import StarButton from "@/components/ui/StarButton.vue";
import UpstreamCount from "@/components/ui/UpstreamCount.vue";
import BranchMenuArrow from "./BranchMenuArrow.vue";
import PickerRow from "./PickerRow.vue";

const props = defineProps<{
  b: Branch;
  text: string;
  dim: number;
  depth: number;
  positions: readonly number[];
  active: boolean;
}>();
const branches = useBranchesStore();

const favourite = computed(() => branches.isFavourite(props.b));
const title = computed(() => {
  const b = props.b;
  const what = b.isHead
    ? t("toolbar.branch.checkedOut", { branch: b.branch })
    : b.kind === "remote"
      ? t("toolbar.branch.trackTitle", { branch: b.branch, remote: b.name })
      : `git switch ${b.branch}`;
  return `${what}\n${t("sidebar.lastCommit", { when: relativeTime(b.lastCommit) })}`;
});
</script>

<template>
  <PickerRow :depth="depth" :active="active" :class="{ head: b.isHead, fav: favourite }" :title="title">
    <span class="lead">
      <GitBranchIcon class="icon" :size="13" aria-hidden="true" />
      <StarButton
        :on="favourite"
        :title="t(favourite ? 'sidebar.star.remove' : 'sidebar.star.add')"
        @click.stop="branches.toggleFavourite(b)"
      />
    </span>
    <MatchText class="name" :text="text" :positions="positions" :dim="dim" />
    <UpstreamCount v-if="b.ahead" direction="ahead" :count="b.ahead" />
    <UpstreamCount v-if="b.behind" direction="behind" :count="b.behind" />
    <span v-if="b.upstream" class="upstream">{{ b.upstream }}</span>
    <BranchMenuArrow :branch="b" />
  </PickerRow>
</template>

<style scoped>
/* The icon and the star share one place: the star shows when on, or while the row is hovered. */
.lead {
  position: relative;
  display: inline-flex;
  flex: none;
  width: var(--fold);
  height: var(--fold);
  align-items: center;
  justify-content: center;
}

.lead .star {
  position: absolute;
  inset: 0;
}

.icon {
  color: var(--text-muted);
}

.fav .icon,
.row:hover .icon {
  visibility: hidden;
}

.row:hover .star {
  visibility: visible;
}

.row:hover .arrow,
.row.highlighted .arrow {
  visibility: visible;
}

.head .name {
  font-weight: 600;
}

.upstream {
  padding-left: var(--s8);
  max-width: 45%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}

.name + .count,
.name + .upstream,
.name + .arrow {
  margin-left: auto;
}
</style>
