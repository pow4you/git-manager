<script setup lang="ts">
// A GitHub or GitLab profile picture, cached on disk by the backend; initials while it loads or
// without one. `host` is the account's host; github.com when not given.
import { computed, ref, watch } from "vue";
import { useForgeVM } from "@/viewmodels/forge";

/** `size` is in rem. */
const props = withDefaults(
  defineProps<{ login: string | null | undefined; host?: string | null; size?: number; label?: string }>(),
  { host: undefined, size: 1.125, label: undefined },
);

// One request per host and login for the whole session.
const cache = ((globalThis as { __avatars?: Map<string, Promise<string | null>> }).__avatars ??= new Map());

const forge = useForgeVM();
const src = ref<string | null>(null);
watch(
  () => [props.login, props.host] as const,
  async ([login, host]) => {
    src.value = null;
    if (!login) return;
    const onHost = host && host !== "github.com" ? host : undefined;
    const key = `${onHost ?? ""}/${login.toLowerCase()}`;
    if (!cache.has(key)) cache.set(key, forge.avatar(login, onHost).catch(() => null));
    const url = await cache.get(key)!;
    if (props.login === login && props.host === host) src.value = url;
  },
  { immediate: true },
);

const initials = computed(() => (props.label ?? props.login ?? "?").trim().slice(0, 1).toUpperCase());
const box = computed(() => ({ width: `${props.size}rem`, height: `${props.size}rem` }));
</script>

<template>
  <img v-if="src" class="shrink-0 rounded-full align-middle" :src="src" :style="box" alt="" />
  <span
    v-else
    class="inline-flex shrink-0 items-center justify-center rounded-full align-middle bg-bg-hover text-muted font-semibold leading-none"
    :style="{ ...box, fontSize: `${size * 0.55}rem` }"
  >
    {{ initials }}
  </span>
</template>
