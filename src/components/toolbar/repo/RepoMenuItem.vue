<script setup lang="ts">
// Box: one repository in the picker: the favourite star, the host's mark when it is published, name
// and path; at the right who contributes, the owner, and when it changed last. A click opens it;
// × (shown on hover) takes it off the list and leaves the folder as it is.
import { CloudIcon, XIcon } from "@lucide/vue";
import { computed } from "vue";
import { relativeTime, formatWhen } from "@/format";
import { GithubIcon } from "@/githubIcon";
import { t } from "@/i18n";
import { openRepoMenu } from "@/menus";
import type { RepoRow } from "@/viewmodels/repoPicker";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import IconButton from "@/components/ui/IconButton.vue";
import MatchText from "@/components/ui/MatchText.vue";
import StarButton from "@/components/ui/StarButton.vue";
import ContributorStack from "./ContributorStack.vue";

const props = defineProps<{ row: RepoRow; active: boolean }>();
const repos = useRepositoriesVM();

const forge = computed(() => props.row.details?.forge ?? null);
const edited = computed(() => props.row.details?.edited ?? null);
</script>

<template>
  <div
    class="group/row flex items-center gap-5 py-5 pl-3 pr-5 rounded-[0.25rem] cursor-default hover:bg-bg-hover"
    :class="active && 'bg-bg-hover'"
    role="option"
    :aria-selected="active"
    @click="repos.picker.pick(row.repo)"
    @contextmenu.prevent.stop="openRepoMenu(row.repo, forge?.webUrl ?? null, $event.clientX, $event.clientY)"
  >
    <!-- Faded instead of hidden, so that a click on the star never opens the repository. -->
    <StarButton
      class="flex-none size-pill m-2 aspect-square visible"
      :class="!row.favourite && 'opacity-0 group-hover/row:opacity-100 group-aria-selected/row:opacity-100 focus-visible:opacity-100'"
      :on="row.favourite"
      :title="t(row.favourite ? 'sidebar.star.remove' : 'sidebar.star.add')"
      @click.stop="repos.picker.toggleFavourite(row.repo)"
    />
    <div class="flex-1 min-w-0">
      <div class="flex items-center gap-5">
        <span v-if="forge" class="inline-flex flex-none text-muted" :title="t('toolbar.repo.published', { repo: `${forge.host}/${forge.owner}/${forge.name}` })">
          <component :is="forge.kind === 'github' ? GithubIcon : CloudIcon" :size="13" aria-hidden="true" />
        </span>
        <MatchText :class="repos.isCurrent(row.repo) && 'font-semibold'" :text="row.repo.name" :positions="row.positions" />
        <span class="flex flex-none items-center gap-5 ml-auto pl-8">
          <ContributorStack v-if="row.details?.contributorCount" :people="row.details.contributors" :count="row.details.contributorCount" />
          <span v-if="forge" class="max-w-[8rem] truncate text-10 text-muted" :title="t('toolbar.repo.owner', { owner: forge.owner })">{{ forge.owner }}</span>
        </span>
      </div>
      <div class="flex items-center text-10 text-muted">
        <span class="min-w-0 truncate" :title="row.repo.path">{{ row.repo.path }}</span>
        <span v-if="edited" class="flex-none ml-auto pl-8" :title="t('toolbar.repo.edited', { when: relativeTime(edited) })">{{ formatWhen(edited) }}</span>
      </div>
    </div>
    <IconButton
      class="flex-none size-pill invisible group-hover/row:visible group-aria-selected/row:visible"
      :title="t('toolbar.repo.removeTitle')"
      @click.stop="repos.remove(row.repo)"
    >
      <XIcon :size="12" aria-hidden="true" />
    </IconButton>
  </div>
</template>
