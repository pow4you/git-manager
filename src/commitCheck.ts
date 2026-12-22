// What is left of a commit receipt after the things the person already said are fine. A key names
// one thing about one file, branch or author, so saying yes once does not cover something new.
import type { CommitReceipt } from "@/gateway/changes";

/** What the commit dialog asks about: the receipt, and the protected branch it would go to. */
export interface CommitCheck {
  receipt: CommitReceipt;
  protectedBranch: string | null;
}

const authorKey = (r: CommitReceipt) => `author:${r.author?.name} <${r.author?.email}>`;

/** The receipt without what is in `fine`; null when nothing is left to ask about. */
export function leftToAsk({ receipt: r, protectedBranch }: CommitCheck, fine: ReadonlySet<string>): CommitCheck | null {
  const not = (kind: string) => (path: string) => !fine.has(`${kind}:${path}`);
  const receipt: CommitReceipt = {
    author: r.author && !fine.has(authorKey(r)) ? r.author : null,
    lineEndings: r.lineEndings.filter(not("endings")),
    whitespace: r.whitespace.filter(not("space")),
    large: r.large.filter((f) => not("large")(f.path)),
    generated: r.generated.filter(not("generated")),
    caseOnly: r.caseOnly.filter((c) => not("case")(c.to)),
  };
  const branch = protectedBranch && not("protected")(protectedBranch) ? protectedBranch : null;
  const left = { receipt, protectedBranch: branch };
  return keysOf(left).length ? left : null;
}

/** The keys of everything a check asks about. */
export function keysOf({ receipt: r, protectedBranch }: CommitCheck): string[] {
  return [
    ...(r.author ? [authorKey(r)] : []),
    ...r.lineEndings.map((p) => `endings:${p}`),
    ...r.whitespace.map((p) => `space:${p}`),
    ...r.large.map((f) => `large:${f.path}`),
    ...r.generated.map((p) => `generated:${p}`),
    ...r.caseOnly.map((c) => `case:${c.to}`),
    ...(protectedBranch ? [`protected:${protectedBranch}`] : []),
  ];
}
