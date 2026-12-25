<script setup lang="ts">
// Box: a file as a picture, sound, video, PDF or document instead of lines, before and after the
// change. Says why when it cannot be shown: too large, kept in LFS, or in a format the system does
// not know. A new or deleted file has one version.
import { computed, ref, watch } from "vue";
import { formatSize } from "@/cloneOptions";
import { useDiff } from "@/composables/useDiff";
import { useNarrow } from "@/composables/useNarrow";
import { useVersions } from "@/composables/useVersions";
import { documentKind, mediaKind } from "@/media/kinds";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import Skeleton from "@/components/ui/Skeleton.vue";
import AudioCompare from "./AudioCompare.vue";
import DocumentCompare from "./DocumentCompare.vue";
import ImageCompare from "./ImageCompare.vue";
import PdfCompare from "./PdfCompare.vue";
import VideoCompare from "./VideoCompare.vue";

const diff = useDiff();
const { versions, stopped, readLarge } = useVersions(() => diff.source);
const kind = computed(() => mediaKind(diff.path));

const box = ref<HTMLElement | null>(null);
const narrow = useNarrow(box);
const broken = ref(false);
/** New contents start a new view; pictures take them in and keep their zoom. */
const round = ref(0);
watch(versions, () => {
  broken.value = false;
  round.value++;
});

const sizes = computed(() => {
  const { old, new: now } = versions.value ?? {};
  if (!old && !now) return "";
  if (!old) return `${t("media.added")}, ${formatSize(now!.data.length)}`;
  if (!now) return `${t("media.deleted")}, ${formatSize(old.data.length)}`;
  return `${formatSize(old.data.length)} → ${formatSize(now.data.length)}`;
});
</script>

<template>
  <div ref="box" class="media flex flex-col gap-8 h-full p-13">
    <p v-if="stopped" class="m-0 text-muted">
      <template v-if="stopped.why === 'ask'">{{ t("media.askFirst", { size: formatSize(stopped.size) }) }} <Button variant="link" @click="readLarge">{{ t("media.show") }}</Button></template>
      <template v-else-if="stopped.why === 'lfs'">{{ t("media.lfsMissing") }}</template>
      <template v-else>{{ t("media.tooLarge", { size: formatSize(stopped.size) }) }}</template>
    </p>
    <Skeleton v-else-if="!versions" :label="t('media.loading')" :n="9" />
    <template v-else>
      <p v-if="broken" class="m-0">{{ t("media.cannotShow") }}</p>
      <ImageCompare v-else-if="kind === 'image'" class="flex-1" :old="versions.old?.url ?? null" :new="versions.new?.url ?? null" :size="sizes" :narrow="narrow" @broken="broken = true" />
      <VideoCompare v-else-if="kind === 'video'" :key="`v${round}`" class="flex-1" :old="versions.old?.url ?? null" :new="versions.new?.url ?? null" :size="sizes" :narrow="narrow" @broken="broken = true" />
      <AudioCompare v-else-if="kind === 'audio'" :key="`a${round}`" :old="versions.old?.url ?? null" :new="versions.new?.url ?? null" :size="sizes" @broken="broken = true" />
      <PdfCompare v-else-if="kind === 'pdf'" :key="`p${round}`" class="flex-1" :old="versions.old?.data ?? null" :new="versions.new?.data ?? null" :size="sizes" :narrow="narrow" @broken="broken = true" />
      <DocumentCompare v-else :key="`d${round}`" class="flex-1" :kind="documentKind(diff.path)" :old="versions.old?.data ?? null" :new="versions.new?.data ?? null" :size="sizes" :narrow="narrow" @broken="broken = true" />
    </template>
  </div>
</template>
