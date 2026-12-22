/** A commit message as git takes it: summary, blank line, description. Without a summary its first
 * line is empty; the backend writes the summary then and keeps the description. */
export function messageText({ summary, description }: { summary: string; description: string }): string {
  return description.trim() ? `${summary.trim()}\n\n${description.trim()}` : summary.trim();
}
