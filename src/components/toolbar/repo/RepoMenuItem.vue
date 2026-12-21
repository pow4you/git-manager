<script setup lang="ts">
// Box: one repository in the list: name and path; a click opens it, Remove (shown on hover) takes
// it off the list and leaves the folder as it is.
import { XIcon } from "@lucide/vue";
import type { RepoEntry } from "@/gateway/repositories";
import { t } from "@/i18n";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Button from "@/components/ui/Button.vue";
import { useDropdown } from "@/components/ui/dropdown";

const props = defineProps<{ repo: RepoEntry }>();
const repos = useRepositoriesVM();
const dropdown = useDropdown();

function open() {
  dropdown?.close();
  void repos.open(props.repo);
}
</script>

<template>
  <div class="group/item grid grid-cols-[1fr_auto] py-5 px-8 rounded-[0.25rem] cursor-default hover:bg-bg-hover" :title="repo.path" @click="open">
    <span :class="repos.isCurrent(repo) && 'font-semibold'">{{ repo.name }}</span>
    <span class="col-start-1 truncate text-10 text-muted">{{ repo.path }}</span>
    <Button
      variant="link"
      class="col-start-2 row-[1/span_2] self-center gap-2 invisible group-hover/item:visible text-12"
      :title="t('toolbar.repo.removeTitle')"
      @click.stop="repos.remove(repo)"
    >
      <XIcon :size="12" aria-hidden="true" />{{ t("toolbar.repo.remove") }}
    </Button>
  </div>
</template>
