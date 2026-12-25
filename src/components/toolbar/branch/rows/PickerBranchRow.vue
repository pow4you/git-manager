<script setup lang="ts">
// Box: a branch in the picker: a branch icon or the favourite star, the name (matched letters
// bold), ahead and behind, the upstream muted, and › to the branch menu. The checked-out branch
// is bold.
import { ChevronRightIcon, GitBranchIcon } from "@lucide/vue";
import { computed } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import MatchText from "@/components/ui/MatchText.vue";
import StarButton from "@/components/ui/StarButton.vue";
import UpstreamCount from "@/components/ui/UpstreamCount.vue";
import PickerRow from "./PickerRow.vue";
import { useBranchesVM } from "@/viewmodels/branches";
import { relativeTime } from "@/format";

const props = defineProps<{
  b: Branch;
  text: string;
  dim: number;
  depth: number;
  positions: readonly number[];
  active: boolean;
}>();
const branchesVM = useBranchesVM();
const picker = useBranchesVM().picker;

const favourite = computed(() => branchesVM.isFavourite(props.b));
const title = computed(() => {
  const b = props.b;
  const what = b.isHead
    ? t("toolbar.branch.checkedOut", { branch: b.branch })
    : b.kind === "remote"
      ? t("toolbar.branch.trackTitle", { branch: b.branch, remote: b.name })
      : `git switch ${b.branch}`;
  return `${what}\n${t("sidebar.lastCommit", { when: relativeTime(b.lastCommit) })}`;
});

/** › opens the branch menu beside it, a right-click opens it where it is. */
function openMenu(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  picker.openBranchMenu(props.b, box.right + 4, box.top);
}
</script>

<template>
  <PickerRow
    :depth="depth"
    :active="active"
    :title="title"
    @contextmenu.prevent.stop="picker.openBranchMenu(b, $event.clientX, $event.clientY)"
  >
    <!-- The icon and the star share one place: the star shows when on, or while the row is hovered. -->
    <span class="relative inline-flex flex-none items-center justify-center w-fold h-fold">
      <GitBranchIcon class="text-muted" :class="favourite ? 'invisible' : 'group-hover/row:invisible'" :size="13" aria-hidden="true" />
      <StarButton
        class="absolute inset-0"
        :on="favourite"
        :title="t(favourite ? 'sidebar.star.remove' : 'sidebar.star.add')"
        @click.stop="branchesVM.toggleFavourite(b)"
      />
    </span>
    <MatchText :class="b.isHead && 'font-semibold'" :text="text" :positions="positions" :dim="dim" />
    <!-- Whatever comes first after the name goes to the right. -->
    <UpstreamCount v-if="b.ahead" class="count ml-auto" direction="ahead" :count="b.ahead" />
    <UpstreamCount v-if="b.behind" class="count" :class="!b.ahead && 'ml-auto'" direction="behind" :count="b.behind" />
    <span
      v-if="b.upstream"
      class="upstream pl-8 max-w-[45%] truncate text-10 text-muted"
      :class="!b.ahead && !b.behind && 'ml-auto'"
      >{{ b.upstream }}</span
    >
    <!-- Hidden until the row is hovered or highlighted. -->
    <Button
      variant="quiet"
      icon
      class="arrow size-[1.125rem] text-muted hover:text-fg invisible group-hover/row:visible group-aria-selected/row:visible"
      :class="!b.ahead && !b.behind && !b.upstream && 'ml-auto'"
      :title="t('toolbar.branch.menu')"
      :aria-label="t('toolbar.branch.menu')"
      @click.stop="openMenu"
    >
      <ChevronRightIcon :size="13" aria-hidden="true" />
    </Button>
  </PickerRow>
</template>
