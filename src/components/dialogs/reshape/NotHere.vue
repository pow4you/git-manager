<script setup lang="ts">
// Box: why the commit asked for is not on the board, or why the board is empty, and the branches to
// reshape on instead: one click switches there and opens the board again.
import { ShuffleIcon } from "@lucide/vue";
import { computed } from "vue";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useReshape } from "./reshape";

const r = useReshape();
const why = computed(() => {
  const p = r.plan;
  if (!p) return "";
  const words = { branch: p.branch, sha: shortSha(p.base), subject: p.baseSubject };
  if (p.missing) return t(`dialogs.reshape.missing.${p.missing}`, words);
  return t(p.stops === "merge" ? "dialogs.reshape.nothing.merge" : "dialogs.reshape.nothing.own", words);
});
</script>

<template>
  <section v-if="r.plan" class="grid gap-8 mb-8 py-8 px-13 border border-border rounded-8 bg-bg-subtle">
    <p class="m-0">{{ why }}</p>
    <template v-if="r.plan.branches.length">
      <p class="m-0 text-muted">{{ t(r.plan.missing ? "dialogs.reshape.elsewhere.has" : "dialogs.reshape.elsewhere.other") }}</p>
      <ul class="grid gap-5 list-none m-0 p-0">
        <li v-for="b in r.plan.branches" :key="b.name" class="flex items-center gap-8 min-w-0">
          <Button type="button" :disabled="r.busy" @click="r.goTo(b.name)">
            <ShuffleIcon :size="14" aria-hidden="true" />
            {{ t("dialogs.reshape.elsewhere.go", { branch: b.name }) }}
          </Button>
          <span v-if="b.merged" class="min-w-0 text-12 text-muted">{{ t("dialogs.reshape.elsewhere.merged", { branch: r.plan.branch }) }}</span>
        </li>
      </ul>
    </template>
    <p v-else-if="!r.rows.length" class="m-0 text-muted">{{ t("dialogs.reshape.nothing.next", { branch: r.plan.branch }) }}</p>
  </section>
</template>
