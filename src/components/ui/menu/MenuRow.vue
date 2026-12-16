<script setup lang="ts">
// Element: one item of a context menu: a line icon, the label, and on the right either variant
// chips (a small segmented control) or the arrow of a submenu. Clicking the label runs the default
// chip (drawn as selected); clicking a chip runs that one. A destructive item's icon turns red on
// hover. The submenu, when open, is passed in the slot; Floating UI puts it beside the item, or on
// the other side when there is no room. The classes row, main, chips, chip and side are hooks for
// MenuList's arrow keys, not styles.
import { computePosition, flip, offset, shift } from "@floating-ui/dom";
import { computed, nextTick, ref, watch } from "vue";
import { CheckIcon, ChevronRight } from "lucide-vue-next";
import type { MenuItem } from "@/menus/types";
import { tooltip } from "@/menus/types";
import { useMenuStore } from "@/stores/menu";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ item: MenuItem; lead: boolean; open: boolean }>();
defineEmits<{ activate: []; hover: [] }>();
const menu = useMenuStore();

const variants = computed(() => props.item.variants ?? []);
const chosen = computed(() => (variants.value.length ? menu.defaultVariant(props.item) : undefined));
/** An item with chips is disabled when none of them applies. */
const disabled = computed(() => !!props.item.disabled || (variants.value.length > 0 && !chosen.value));
const title = computed(() =>
  chosen.value && !props.item.disabled ? (tooltip(chosen.value) ?? tooltip(props.item)) : tooltip(props.item),
);

const row = ref<HTMLElement | null>(null);
const side = ref<HTMLElement | null>(null);
const sidePos = ref({ left: 0, top: 0 });
watch(
  () => props.open,
  async (open) => {
    if (!open) return;
    await nextTick();
    if (!row.value || !side.value) return;
    // Its first item level with this one: up by the submenu's padding and border.
    const { x, y } = await computePosition(row.value, side.value, {
      strategy: "absolute",
      placement: "right-start",
      middleware: [offset({ mainAxis: 6, crossAxis: -6 }), flip({ padding: 4 }), shift({ padding: 4 })],
    });
    sidePos.value = { left: x, top: y };
  },
  { immediate: true },
);
</script>

<template>
  <li ref="row" class="row relative flex items-center gap-5" @mouseenter="$emit('hover')">
    <Button
      variant="quiet"
      class="main flex-auto justify-start gap-8 min-w-0 text-left group hover:enabled:bg-bg-hover focus-visible:bg-bg-hover focus-visible:outline-0"
      :class="{ 'bg-bg-hover': open }"
      :role="item.checked === undefined ? 'menuitem' : 'menuitemradio'"
      :aria-checked="item.checked"
      :aria-haspopup="item.submenu ? 'menu' : undefined"
      :aria-expanded="item.submenu ? open : undefined"
      :disabled="disabled"
      :title="title"
      @click="$emit('activate')"
    >
      <span
        v-if="lead"
        class="inline-flex shrink-0 w-[0.875rem] text-muted"
        :class="{ 'group-hover:group-enabled:text-danger group-focus-visible:text-danger': item.danger }"
      >
        <CheckIcon v-if="item.checked" class="text-accent" :size="13" aria-hidden="true" />
        <component :is="item.icon" v-else-if="item.icon" :size="14" aria-hidden="true" />
      </span>
      <span class="flex-1 min-w-0 truncate">{{ item.label }}</span>
      <ChevronRight v-if="item.submenu" class="shrink-0 text-muted" :size="13" aria-hidden="true" />
    </Button>
    <span
      v-if="variants.length"
      class="chips inline-flex shrink-0 mr-5 border border-border rounded-[0.3125rem] overflow-hidden"
      role="group"
      :aria-label="item.label"
    >
      <Button
        v-for="v in variants"
        :key="v.label"
        variant="quiet"
        class="chip py-0 px-5 rounded-none border-0 border-l border-l-border first:border-l-0 text-10 leading-[1.25rem] text-muted hover:enabled:bg-bg-hover hover:enabled:text-fg focus-visible:bg-bg-hover focus-visible:text-fg focus-visible:outline-0 disabled:opacity-45"
        :class="{ 'bg-bg-selected text-fg font-semibold': v === chosen }"
        :disabled="!!item.disabled || !!v.disabled"
        :title="item.disabled ? tooltip(item) : tooltip(v)"
        @click="menu.runVariant(item, v)"
      >
        {{ v.label }}
      </Button>
    </span>
    <div
      v-if="item.submenu && open"
      ref="side"
      class="side absolute z-10 min-w-[12rem] p-5 bg-bg border border-border rounded-8 shadow-pop"
      :style="{ left: `${sidePos.left}px`, top: `${sidePos.top}px` }"
    >
      <slot />
    </div>
  </li>
</template>
