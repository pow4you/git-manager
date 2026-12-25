<script setup lang="ts">
// Element: opens the file in the IDE at its first change, or a binary file in the application the
// system has for it. Right-click has all the ways. Not for a deleted file. Only the icon in a narrow bar.
import { ExternalLinkIcon, SquareArrowOutUpRightIcon } from "@lucide/vue";
import { computed } from "vue";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import { openFileMenu } from "@/menus";
import Button from "@/components/ui/Button.vue";
import { useAppVM } from "@/viewmodels/app";

const diff = useDiff();
const settings = useAppVM();

const label = computed(() => (diff.binary ? t("menus.openIn.application") : t("diff.open", { ide: settings.ideName })));
const title = computed(() => [label.value, !diff.binary && t("diff.openTitle"), t("diff.openMore")].filter(Boolean).join("\n"));

const open = () => (diff.binary ? diff.openInApplication() : diff.open(diff.firstLine));
const menu = (e: MouseEvent) =>
  openFileMenu({ path: diff.path, status: diff.deleted ? "D" : "M", lines: { added: 0, deleted: 0, binary: diff.binary, capped: false } }, e.clientX, e.clientY);
</script>

<template>
  <Button :disabled="diff.deleted" :title="title" :aria-label="label" @click="open" @contextmenu.prevent.stop="menu">
    <component :is="diff.binary ? ExternalLinkIcon : SquareArrowOutUpRightIcon" class="flex-none" :size="14" aria-hidden="true" />
    <span class="@max-[34em]/bar:hidden">{{ label }}</span>
  </Button>
</template>
