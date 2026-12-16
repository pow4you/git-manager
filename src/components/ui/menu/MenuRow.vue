<script setup lang="ts">
// Element: one item of a context menu: a line icon, the label, and on the right either variant
// chips (a small segmented control) or the arrow of a submenu. Choosing the label runs the default
// chip (drawn as selected); clicking a chip runs that one. → and ← move between the label and its
// chips, ↑ and ↓ from a chip go on to the next item. A destructive item's icon turns red while it is
// highlighted (focused: Reka moves the focus with the mouse too). The item, the choice and the
// submenu are Reka UI's; the chips are ours.
import { CheckIcon, ChevronRight } from "lucide-vue-next";
import {
  DropdownMenuCheckboxItem,
  DropdownMenuItem,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "reka-ui";
import { computed } from "vue";
import type { MenuItem } from "@/menus/types";
import { tooltip } from "@/menus/types";
import { useMenuStore } from "@/stores/menu";
import Button from "@/components/ui/Button.vue";
import MenuList from "./MenuList.vue";

const props = defineProps<{ item: MenuItem; lead: boolean }>();
const menu = useMenuStore();

const variants = computed(() => props.item.variants ?? []);
const chosen = computed(() => (variants.value.length ? menu.defaultVariant(props.item) : undefined));
/** An item with chips is disabled when none of them applies. */
const disabled = computed(() => !!props.item.disabled || (variants.value.length > 0 && !chosen.value));
const title = computed(() =>
  chosen.value && !props.item.disabled ? (tooltip(chosen.value) ?? tooltip(props.item)) : tooltip(props.item),
);

/** Runs the item: its default chip, else its own action. */
function run() {
  if (chosen.value) return menu.runVariant(props.item, chosen.value);
  menu.close();
  props.item.run?.();
}

const ITEM =
  "group flex flex-auto items-center justify-start gap-8 min-w-0 py-5 px-13 border border-transparent rounded-8 font-medium whitespace-nowrap text-left cursor-pointer outline-none transition focus:bg-bg-hover data-disabled:opacity-50 data-disabled:cursor-default";
const PANEL =
  "z-10 flex flex-col min-w-[12rem] p-5 bg-bg text-fg border border-border rounded-8 shadow-pop outline-none animate-drop origin-(--reka-dropdown-menu-sub-content-transform-origin)";

/** → and ← between the label and the chips that apply; ↑ and ↓ from a chip to the item above or below. */
function onKey(e: KeyboardEvent) {
  const target = e.target as HTMLElement;
  const row = e.currentTarget as HTMLElement;
  const stops = [...row.querySelectorAll<HTMLElement>("[role^=menuitem], .chip:not(:disabled)")];
  const at = stops.indexOf(target);
  if (at < 0) return;
  if (e.key === "ArrowRight" && at < stops.length - 1) stops[at + 1].focus();
  else if (e.key === "ArrowLeft" && at > 0) stops[at - 1].focus();
  else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && at > 0) {
    const list = row.closest("[role=menu]");
    const items = [...(list?.querySelectorAll<HTMLElement>("[role^=menuitem]:not([data-disabled])") ?? [])].filter(
      (i) => i.closest("[role=menu]") === list,
    );
    const i = items.indexOf(stops[0]);
    items[(i + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus();
  } else return;
  e.preventDefault();
  e.stopPropagation();
}
</script>

<template>
  <DropdownMenuSub v-if="item.submenu">
    <DropdownMenuSubTrigger :class="[ITEM, 'data-[state=open]:bg-bg-hover']" :disabled="disabled" :title="title">
      <span v-if="lead" class="inline-flex shrink-0 w-[0.875rem] text-muted">
        <component :is="item.icon" v-if="item.icon" :size="14" aria-hidden="true" />
      </span>
      <span class="flex-1 min-w-0 truncate">{{ item.label }}</span>
      <ChevronRight class="shrink-0 text-muted" :size="13" aria-hidden="true" />
    </DropdownMenuSubTrigger>
    <!-- Its first item level with this one: up by the submenu's padding and border. -->
    <DropdownMenuSubContent
      :class="PANEL"
      :side-offset="6"
      :align-offset="-6"
      :collision-padding="4"
      sticky="always"
      prioritize-position
      @escape-key-down="(e: KeyboardEvent) => e.preventDefault()"
    >
      <MenuList :items="item.submenu" />
    </DropdownMenuSubContent>
  </DropdownMenuSub>
  <div v-else class="flex items-center gap-5" @keydown="onKey">
    <component
      :is="item.checked === undefined ? DropdownMenuItem : DropdownMenuCheckboxItem"
      v-bind="item.checked === undefined ? {} : { modelValue: item.checked }"
      :class="ITEM"
      :disabled="disabled"
      :title="title"
      @select="run"
    >
      <span v-if="lead" class="inline-flex shrink-0 w-[0.875rem] text-muted" :class="{ 'group-focus:text-danger': item.danger }">
        <CheckIcon v-if="item.checked" class="text-accent" :size="13" aria-hidden="true" />
        <component :is="item.icon" v-else-if="item.icon" :size="14" aria-hidden="true" />
      </span>
      <span class="flex-1 min-w-0 truncate">{{ item.label }}</span>
    </component>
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
        tabindex="-1"
        class="chip py-0 px-5 rounded-none border-0 border-l border-l-border first:border-l-0 text-10 leading-[1.25rem] text-muted hover:enabled:bg-bg-hover hover:enabled:text-fg focus-visible:bg-bg-hover focus-visible:text-fg focus-visible:outline-0 disabled:opacity-45"
        :class="{ 'bg-bg-selected text-fg font-semibold': v === chosen }"
        :disabled="!!item.disabled || !!v.disabled"
        :title="item.disabled ? tooltip(item) : tooltip(v)"
        @click="menu.runVariant(item, v)"
      >
        {{ v.label }}
      </Button>
    </span>
  </div>
</template>
