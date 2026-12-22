// Asking before a batch download in a partial clone (M44): a read that needs file contents the clone
// left out fails and says how many; after a yes it runs again and may fetch them, in one go.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { NOT_DOWNLOADED } from "./history";

/** How many versions of files the error says are missing: 0 when it does not say, null when it is another error. */
export function missingContents(error: unknown): number | null {
  const text = String(error);
  if (!text.startsWith(NOT_DOWNLOADED)) return null;
  return Number(/^[^:]*: (\d+)$/.exec(text)?.[1] ?? 0);
}

/** Runs `read`; when contents are missing, asks and runs it again with `download`. Null when the answer is no. */
export async function askingToDownload<T>(read: (download: boolean) => Promise<T>): Promise<T | null> {
  try {
    return await read(false);
  } catch (e) {
    const n = missingContents(e);
    if (n === null) throw e;
    const yes = await useDialogsStore().confirm({
      title: t("operations.download.title"),
      message: n ? t("operations.download.message", { n: n.toLocaleString() }, n) : t("operations.download.some"),
      note: t("operations.download.note"),
      confirmLabel: t("operations.download.confirm"),
    });
    return yes ? await read(true) : null;
  }
}
