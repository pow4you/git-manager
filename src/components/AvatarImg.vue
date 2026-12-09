<script setup lang="ts">
// A GitHub profile picture, cached on disk by the backend; initials while it loads or without one.
import { computed, ref, watch } from "vue";
import { api } from "../api";

/** `size` is in rem. */
const props = withDefaults(defineProps<{ login: string | null | undefined; size?: number; label?: string }>(), {
  size: 1.125,
  label: undefined,
});

// One request per login for the whole session.
const cache = ((globalThis as { __avatars?: Map<string, Promise<string | null>> }).__avatars ??= new Map());

const src = ref<string | null>(null);
watch(
  () => props.login,
  async (login) => {
    src.value = null;
    if (!login) return;
    const key = login.toLowerCase();
    if (!cache.has(key)) cache.set(key, api.githubAvatar(login).catch(() => null));
    const url = await cache.get(key)!;
    if (props.login === login) src.value = url;
  },
  { immediate: true },
);

const initials = computed(() => (props.label ?? props.login ?? "?").trim().slice(0, 1).toUpperCase());
const box = computed(() => ({ width: `${props.size}rem`, height: `${props.size}rem` }));
</script>

<template>
  <img v-if="src" class="avatar" :src="src" :style="box" alt="" />
  <span v-else class="avatar initials" :style="{ ...box, fontSize: `${size * 0.55}rem` }">
    {{ initials }}
  </span>
</template>

<style scoped>
.avatar {
  flex: none;
  border-radius: 50%;
  vertical-align: middle;
}

.initials {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--bg-hover);
  color: var(--text-muted);
  font-weight: 600;
  line-height: 1;
}
</style>
