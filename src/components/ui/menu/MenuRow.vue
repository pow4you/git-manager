<script setup lang="ts">
// Element: one item of a context menu: a line icon, the label, and on the right either variant
// chips or the arrow of a submenu. Clicking the label runs the default chip (drawn as selected);
// clicking a chip runs that one. A destructive item's icon turns red on hover. The submenu, when
// open, is passed in the slot and shown beside the item.
import { computed } from "vue";
import { CheckIcon, ChevronRight } from "lucide-vue-next";
import type { MenuItem } from "@/menus/types";
import { tooltip } from "@/menus/types";
import { useMenuStore } from "@/stores/menu";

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
</script>

<template>
  <li class="row" :class="{ open }" @mouseenter="$emit('hover')">
    <button
      class="main"
      :role="item.checked === undefined ? 'menuitem' : 'menuitemradio'"
      :aria-checked="item.checked"
      :aria-haspopup="item.submenu ? 'menu' : undefined"
      :aria-expanded="item.submenu ? open : undefined"
      :class="{ destructive: item.danger }"
      :disabled="disabled"
      :title="title"
      @click="$emit('activate')"
    >
      <span v-if="lead" class="lead">
        <CheckIcon v-if="item.checked" class="check" :size="13" aria-hidden="true" />
        <component :is="item.icon" v-else-if="item.icon" :size="14" aria-hidden="true" />
      </span>
      <span class="label">{{ item.label }}</span>
      <ChevronRight v-if="item.submenu" class="arrow" :size="13" aria-hidden="true" />
    </button>
    <span v-if="variants.length" class="chips" role="group" :aria-label="item.label">
      <button
        v-for="v in variants"
        :key="v.label"
        class="chip"
        :class="{ chosen: v === chosen }"
        :disabled="!!item.disabled || !!v.disabled"
        :title="item.disabled ? tooltip(item) : tooltip(v)"
        @click="menu.runVariant(item, v)"
      >
        {{ v.label }}
      </button>
    </span>
    <div v-if="item.submenu && open" class="side">
      <slot />
    </div>
  </li>
</template>

<style scoped>
.row {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--s5);
}

.main {
  flex: 1 1 auto;
  display: flex;
  align-items: center;
  gap: var(--s8);
  min-width: 0;
  text-align: left;
  border-color: transparent;
  background: transparent;
  white-space: nowrap;
}

.main:hover:not(:disabled),
.main:focus-visible,
.row.open > .main {
  background: var(--bg-hover);
  outline: none;
}

.lead {
  flex: none;
  display: inline-flex;
  width: 0.875rem;
  color: var(--text-muted);
}

.check {
  color: var(--accent);
}

.main.destructive:hover:not(:disabled) .lead,
.main.destructive:focus-visible .lead {
  color: var(--danger);
}

.label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.arrow {
  flex: none;
  color: var(--text-muted);
}

/* A small segmented control. */
.chips {
  flex: none;
  display: inline-flex;
  margin-right: var(--s5);
  border: 0.0625rem solid var(--border);
  border-radius: 0.3125rem;
  overflow: hidden;
}

.chip {
  padding: 0 var(--s5);
  border: none;
  border-radius: 0;
  background: transparent;
  color: var(--text-muted);
  font-size: var(--fs-xs);
  line-height: 1.25rem;
}

.chip + .chip {
  border-left: 0.0625rem solid var(--border);
}

.chip.chosen {
  background: var(--bg-selected);
  color: var(--text);
  font-weight: 600;
}

.chip:hover:not(:disabled),
.chip:focus-visible {
  background: var(--bg-hover);
  color: var(--text);
  outline: none;
}

.chip:disabled {
  opacity: 0.45;
}

.side {
  position: absolute;
  top: -0.3125rem;
  left: 100%;
  z-index: 1;
  min-width: 12rem;
  padding: var(--s5);
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
}
</style>
