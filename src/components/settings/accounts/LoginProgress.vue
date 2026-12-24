<script setup lang="ts">
// Box: a sign-in, from the browser to the account. A ring turns while the browser is open, with the
// code to enter there if there is one. When the account arrives the ring closes into a green check
// mark with a chime, holds, and shrinks away while the account's details come in one quarter after
// the other; then its card takes over. Escape cancels the sign-in, or skips the rest of this.
import { CopyIcon, SquareArrowOutUpRightIcon, XIcon } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { chime } from "@/chime";
import { t } from "@/i18n";
import { useEscapeLayer } from "@/layers";
import { useAccountsVM } from "@/viewmodels/accounts";
import { useAppVM } from "@/viewmodels/app";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";

const accounts = useAccountsVM();
const app = useAppVM();

/** The ring closing into the check mark, how long that holds, and how long the details stay. */
const CLOSE = 111;
const HOLD = 333;
const DETAILS = 666;

const phase = ref<"waiting" | "check" | "details">("waiting");
/** What was waited for: it keeps its room while the check mark shows, so nothing jumps. */
const waited = ref(accounts.pending);
watch(
  () => accounts.pending,
  (p) => p && (waited.value = p),
);

let timer = 0;
const wait = (ms: number) => new Promise<void>((done) => (timer = window.setTimeout(done, ms)));

/** Resolves once the window can be seen: the browser may still cover it. */
function seen() {
  return new Promise<void>((done) => {
    const look = () => {
      if (document.visibilityState !== "visible") return;
      document.removeEventListener("visibilitychange", look);
      done();
    };
    document.addEventListener("visibilitychange", look);
    look();
  });
}

const box = ref<HTMLElement>();
onMounted(() => box.value?.scrollIntoView({ block: "nearest", behavior: "smooth" }));

let gone = false;
watch(
  () => accounts.arrived,
  async (account) => {
    if (!account) return;
    await seen();
    if (gone || !accounts.arrived) return;
    phase.value = "check";
    chime();
    await wait(CLOSE + HOLD);
    phase.value = "details";
    await wait(DETAILS);
    accounts.endArrival();
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  gone = true;
  clearTimeout(timer);
});

useEscapeLayer(() => (accounts.arrived ? accounts.endArrival() : accounts.cancelSignIn()));

const waitsFor = computed(() => {
  const { url, code, label } = waited.value ?? { url: "", code: null, label: "" };
  const key = !url ? "waitStart" : code ? "waitCode" : "waitBrowser";
  return t(`settings.accounts.${key}`, { platform: label });
});
/** The details come in as 1 2, then 3 4: each quarter starts half a step after the one before. */
const QUARTER = "flex items-center gap-8 min-w-0 animate-fade-up [animation-fill-mode:backwards]";
</script>

<template>
  <!-- The rows above and below the ring are equally high, so it stays in the middle, where the details come in. -->
  <div ref="box" class="relative grid grid-rows-[1fr_auto_1fr] justify-items-center gap-13 min-h-[12rem] p-21 border border-border rounded-8 overflow-hidden">
    <div class="flex flex-col items-center justify-end gap-8" :class="{ invisible: phase !== 'waiting' }">
      <template v-if="waited">
        <strong role="status" class="text-16">{{ waitsFor }}</strong>
        <div v-if="waited.code" class="flex items-center gap-8">
          <code class="text-16 font-semibold select-text">{{ waited.code }}</code>
          <Button @click="app.copyText(waited.code, t('settings.accounts.code'))">
            <CopyIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.copyCode") }}
          </Button>
        </div>
      </template>
    </div>
    <svg
      viewBox="0 0 64 64"
      class="flex-none size-[7rem] fill-none stroke-[4] [stroke-linecap:round] [stroke-linejoin:round] transition duration-333"
      :class="{ 'animate-confirm': phase !== 'waiting', 'opacity-0 scale-30': phase === 'details' }"
      aria-hidden="true"
    >
      <circle class="stroke-border" cx="32" cy="32" r="28" />
      <!-- It keeps turning while it closes: once closed, that cannot be seen. -->
      <circle
        class="origin-center animate-spin motion-reduce:animate-none transition-[stroke-dasharray,stroke,fill] duration-111"
        :class="phase === 'waiting' ? 'fill-transparent stroke-accent [stroke-dasharray:28_100]' : 'fill-ok stroke-ok [stroke-dasharray:100_100]'"
        cx="32"
        cy="32"
        r="28"
        pathLength="100"
      />
      <path
        class="stroke-bg stroke-[5] [stroke-dasharray:100_200] transition-[stroke-dashoffset] duration-333"
        :class="phase === 'waiting' ? 'opacity-0 [stroke-dashoffset:101]' : '[stroke-dashoffset:0]'"
        d="M20 33.5 28.5 42 45 24"
        pathLength="100"
      />
    </svg>
    <!-- What else to do, and in the same room later that it is done. -->
    <div class="grid justify-items-center content-start">
      <div v-if="waited" class="[grid-area:1/1] flex flex-col items-center gap-8" :class="{ invisible: phase !== 'waiting' }">
        <p class="m-0 text-center text-muted">{{ t("settings.accounts.waitHint") }}</p>
        <div class="flex gap-5">
          <Button :disabled="!waited.url" @click="app.openPage(waited.url)">
            <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.openAgain") }}
          </Button>
          <Button @click="accounts.cancelSignIn"><XIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.cancel") }}</Button>
        </div>
      </div>
      <strong role="status" class="[grid-area:1/1] text-16 text-center" :class="{ 'opacity-0': phase === 'details' }">
        <template v-if="phase !== 'waiting' && accounts.arrived">{{ t("settings.accounts.arrived", { login: accounts.arrived.login, host: accounts.arrived.host }) }}</template>
      </strong>
    </div>
    <div v-if="phase === 'details' && accounts.arrived" class="absolute inset-0 grid grid-cols-2 content-center gap-x-21 gap-y-13 p-21" aria-hidden="true">
      <span :class="QUARTER" class="justify-end">
        <AvatarImg :login="accounts.arrived.login" :host="accounts.arrived.host" :label="accounts.arrived.label" :size="2.5" />
        <strong class="text-16 truncate">{{ accounts.arrived.name }}</strong>
      </span>
      <span :class="QUARTER" class="text-16 [animation-delay:calc(var(--dur-fast)/2)]"><span class="truncate">{{ accounts.arrived.login }}</span></span>
      <span :class="QUARTER" class="justify-end text-muted [animation-delay:var(--dur-fast)]"><span class="truncate">{{ accounts.arrived.email }}</span></span>
      <span :class="QUARTER" class="text-muted [animation-delay:calc(var(--dur-fast)*1.5)]"><span class="truncate">{{ accounts.arrived.host }}</span></span>
    </div>
  </div>
</template>
