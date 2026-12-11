import { createI18n } from "vue-i18n";
import en from "../locales/en";

export type MessageSchema = typeof en;

/** Every message key, as a dot path: "repos.addDialogTitle". */
type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];
export type MessageKey = Leaves<MessageSchema>;

/** Named values for `{name}` placeholders. */
export type Params = Record<string, string | number>;

export const i18n = createI18n<[MessageSchema], "en", false>({
  legacy: false,
  locale: "en",
  fallbackLocale: "en",
  messages: { en },
});

/**
 * Translates a message. Keys are type-checked (vue-i18n's own `t` takes any string). Pass a
 * number to choose a plural form (`"{n} file | {n} files"`); `n` is set to it unless given.
 */
export function t(key: MessageKey, params?: Params | number, plural?: number): string {
  const g = i18n.global;
  if (typeof params === "number") return g.t(key, params);
  if (plural !== undefined) return g.t(key, { n: plural, ...params }, plural);
  return params ? g.t(key, params) : g.t(key);
}

/** The same function for components, so templates read `t("toolbar.fetch")`. */
export function useT() {
  return t;
}
