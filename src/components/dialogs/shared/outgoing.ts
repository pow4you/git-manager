import { computed, reactive, ref } from "vue";
import type { PushReceipt } from "@/api";
import { errorText } from "@/format";
import { newest } from "@/newest";
import { usePersisted } from "@/persisted";
import { useBranchesVM } from "@/viewmodels/branches";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";

/**
 * What pushing a branch sends, for every dialog that pushes: the receipt, whether the branch is
 * protected, and what looks like a credential without the ones dismissed before. `load` asks.
 */
export function useOutgoing(branch: string, force = false) {
  const path = useRepositoriesVM().current?.path ?? "";
  const receipt = ref<PushReceipt | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const forgeProtects = ref(false);
  /** Findings the person said are fine, by fingerprint, per repository. */
  const dismissed = usePersisted<string[]>(`secrets-ok:${path}`, []);

  const token = newest();
  async function load() {
    const mine = token.begin();
    loading.value = true;
    error.value = null;
    // The forge answers on its own time; the receipt does not wait for it.
    useForgeVM()
      .branchProtected(branch, force)
      .then((yes) => mine() && (forgeProtects.value = yes === true))
      .catch(() => {});
    try {
      const found = await useForgeVM().pushReceipt(branch, force);
      if (mine()) receipt.value = found;
    } catch (e) {
      if (mine()) error.value = errorText(e);
    } finally {
      if (mine()) loading.value = false;
    }
  }

  const findings = computed(() => (receipt.value?.findings ?? []).filter((f) => !dismissed.value.includes(f.id)));
  const dismiss = (id: string) => (dismissed.value = [...dismissed.value, id]);

  /** Who protects the branch it goes to. */
  const protectedBy = computed<"forge" | "layout" | null>(() => {
    if (forgeProtects.value) return "forge";
    return receipt.value && useBranchesVM().roles?.protected.has(receipt.value.remoteBranch) ? "layout" : null;
  });

  return reactive({ force, receipt, loading, error, findings, dismiss, protectedBy, load });
}
export type Outgoing = ReturnType<typeof useOutgoing>;
