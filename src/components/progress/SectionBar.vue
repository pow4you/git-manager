<script setup lang="ts">
// Element: a progress bar in sections, each as wide as it usually takes long. The one under way
// fills as far as is known, or breathes when nobody knows; one that finishes breaks through to
// the next with bubbles and a boost. Hover names a section. At the end the whole bar turns green, or red when it
// failed: strong where it did, lighter for the parts before.
import { onMounted, useTemplateRef, watch } from "vue";
import { breakThrough } from "@/breakthrough";
import type { Progress, Section } from "@/progress";
import { useWorkVM } from "@/viewmodels/work";

const props = defineProps<{ progress: Progress }>();
const work = useWorkVM();
const boxes = useTemplateRef<HTMLElement[]>("boxes");

const finish = (i: number) => {
  const el = boxes.value?.[i];
  const { sections, quiet } = props.progress;
  const next = sections.findIndex((s, n) => n > i && s.state !== "skipped");
  if (el && !quiet) breakThrough(el, boxes.value?.[next], (i + 1) / sections.length);
};
watch(
  () => props.progress.sections.map((s) => s.state),
  (now, before) => {
    if (now.length === before.length) now.forEach((state, i) => state === "done" && before[i] === "now" && finish(i));
  },
  { flush: "post" },
);
// The dialog that had the bar just closed, because the work is done.
onMounted(() => props.progress.over === "done" && finish(props.progress.sections.length - 1));

const unknown = (s: Section) => s.state === "now" && s.percent === null;
const filled = (s: Section) => (s.state === "waiting" ? 0 : s.state === "now" ? (s.percent ?? 100) : 100);
function look(s: Section) {
  if (s.state === "failed") return "bg-danger";
  if (props.progress.over === "failed") return "bg-danger opacity-50";
  const color = props.progress.over === "done" ? "bg-ok" : "bg-accent";
  if (s.state === "skipped") return `${color} opacity-50`;
  return unknown(s) ? `${color} opacity-50 animate-breathe motion-reduce:animate-none` : color;
}
</script>

<template>
  <div class="flex gap-3" role="progressbar" :aria-label="work.textOf(progress)" :aria-valuetext="work.textOf(progress)">
    <div
      v-for="(s, i) in progress.sections"
      :key="i"
      ref="boxes"
      class="relative min-w-0 h-full"
      :style="{ flex: `${s.width} 1 0` }"
      :title="work.sectionText(progress, s)"
    >
      <div class="h-full overflow-hidden rounded-[var(--s3)] bg-border">
        <div class="h-full transition-[width,background-color]" :class="[look(s), s.state === 'done' ? 'duration-111 ease-in' : 'duration-333']" :style="{ width: `${filled(s)}%` }" />
      </div>
    </div>
  </div>
</template>
