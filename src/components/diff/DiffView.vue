<script setup lang="ts">
// Box: a file's diff, or how the file looks (media/MediaDiff.vue) when it is no text or that is asked for: the bar with its path, then its sections (not staged and staged, or the
// commit's change) and their hunks. A work tree file stages lines and hunks; a commit's file is
// read-only. A long diff comes in parts. Above the sections, a note on merge conflicts, or why no
// lines are shown (loading, a large new file with a button to show it, binary, not text, or no content change), with Download where the contents are not here.
import type { FileStatus } from "@/api";
import type { CommitFileRef } from "@/composables/useDiff";
import { provideDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import DiffBar from "./bar/DiffBar.vue";
import DiffSection from "./DiffSection.vue";
import MediaDiff from "./media/MediaDiff.vue";
import { useAppVM } from "@/viewmodels/app";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ file?: FileStatus | null; commit?: CommitFileRef | null; closable?: boolean }>();
const diff = provideDiff(() => props);
const settings = useAppVM();
</script>

<template>
  <section class="diff flex flex-col min-w-0 min-h-0">
    <DiffBar />
    <div class="flex-1 overflow-auto pb-13" :class="diff.busy && 'opacity-70 cursor-progress'">
      <p v-if="diff.conflicted" class="m-13">{{ t("diff.conflictNotice", { ide: settings.ideName }) }}</p>
      <MediaDiff v-if="diff.previewing" :key="`${diff.source.commit?.hash} ${diff.path}`" />
      <template v-else>
      <Skeleton v-if="diff.waiting" class="p-13" :label="t('diff.loading')" :n="9" />
      <p v-if="diff.emptyMessage" class="m-13 text-muted">
        {{ diff.emptyMessage }}
        <Button
          v-if="diff.notDownloaded"
          variant="link"
          :title="t('diff.empty.downloadTitle')"
          @click="diff.downloadContents()"
        >
          {{ t("diff.empty.download") }}
        </Button>
        <Button v-if="diff.diff && diff.diff.askFirst !== null" variant="link" @click="diff.readBig()">{{ t("diff.empty.readAnyway") }}</Button>
      </p>
      <DiffSection v-for="sec in diff.sections" :key="sec.name" :name="sec.name" />
      </template>
    </div>
  </section>
</template>
