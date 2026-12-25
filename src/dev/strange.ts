// `?strange`: the demo with strange text in every name, message, path and error, to see that the
// interface shows it as text and stays in shape. `?strange=fail`: everything that changes something
// fails with it. The backend's side of this is src-tauri/src/checks/vaccine_tests.rs.

const TEXTS = [
  "👩🏽‍🚀 🏳️‍⚧️ 👨‍👩‍👧‍👦 1️⃣ 🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
  "Z\u0351\u036b\u0343\u036aa\u0302\u034a\u0317\u0351\u036b\u0343\u036a\u0302l\u0334\u0321g\u030d\u0328o\u035b\u031c",
  "invoice\u202egpj.exe",
  "שלום עולם العربية",
  "a\u2067b\u2066c",
  "<img src=x onerror=alert(1)><script>alert(1)</script>&lt;b&gt;",
  "{{constructor.constructor('alert(1)')()}} {n} @:app.title | a | b",
  "'; DROP TABLE x; -- $(touch PWNED) `id`",
  "\u001b[31mred\u001b[0m\u0007\u0001",
  "one\u2028two\u2029three",
  "\u200b\u200d\u2060\ufeff",
  "W".repeat(300),
  "﷽﷽﷽",
];

/** Where text of people's is, by its key in an answer. */
const KEYS = new Set(["subject", "message", "author", "committer", "title", "body", "path", "name", "branch", "label", "output", "command", "login", "detail"]);

/** What the interface was given for each plain text, to understand what it sends back. */
const plain = new Map<string, string>();

function lace(text: string): string {
  let n = 0;
  for (const c of text) n = (n * 31 + c.charCodeAt(0)) % 9973;
  const laced = `${text} ${TEXTS[n % TEXTS.length]}`;
  plain.set(laced, text);
  return laced;
}

function each(value: unknown, change: (text: string, key: string) => string, key = ""): unknown {
  if (typeof value === "string") return change(value, key);
  if (Array.isArray(value)) return value.map((v) => each(v, change, key));
  if (value && typeof value === "object" && Object.getPrototypeOf(value) === Object.prototype)
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, each(v, change, k)]));
  return value;
}

export const lacedAnswer = (answer: unknown) => each(answer, (text, key) => (text && KEYS.has(key) ? lace(text) : text));
export const plainArgs = (args: unknown) => each(args, (text) => plain.get(text) ?? text);
export const strangeError = () => `Could not do it: ${TEXTS.join("\n")}`;
