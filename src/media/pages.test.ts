import { describe, expect, it } from "vitest";
import { codeBlock } from "./code";
import { markdownPage } from "./markdown";
import { notebookPage } from "./notebook";

const notebook = (cells: object[], language = "python") => notebookPage(JSON.stringify({ cells, metadata: { language_info: { name: language } }, nbformat: 4 }), (html) => html);
const code = (source: string | string[], outputs: object[] = []) => ({ cell_type: "code", execution_count: 3, source, outputs });
const words = (html: string) => html.replace(/<[^>]*>/g, "");

describe("a block of code", () => {
  it("has the colours of the diffs and its language at the bottom", async () => {
    const html = await codeBlock("const a = 1;\n", "js");
    expect(html).toMatch(/<span style="--light:#[0-9A-F]+;--dark:#[0-9A-F]+">const<\/span>/i);
    expect(html).toContain("<figcaption>JavaScript</figcaption>");
    expect(await codeBlock("int a;", "C++")).toContain("<figcaption>C++</figcaption>");
  });
  it("stays plain in a language it does not know, or in none", async () => {
    expect(await codeBlock("a < b", "constructor")).toBe('<figure class="code"><pre><code>a &#60; b</code></pre><figcaption>constructor</figcaption></figure>');
    expect(await codeBlock("a")).not.toContain("figcaption");
  });
  it("stays plain when it is very long", async () => {
    expect(await codeBlock(`x = "${"a".repeat(6000)}"`, "python")).not.toContain("<span");
  });
  it("lets no code become part of the page", async () => {
    const bad = '</code></pre><img src=x onerror="alert(1)">';
    for (const lang of ["html", "", bad]) expect(await codeBlock(bad, lang)).not.toContain("<img");
  });
});

describe("Markdown", () => {
  it("colours its code blocks, also in a list", async () => {
    const html = await markdownPage("# Hi\n\n- a\n  ```rust,ignore\n  fn main() {}\n  ```\n\n    ~~~\n");
    expect(html).toContain("<h1>Hi</h1>");
    expect(html).toContain("<figcaption>Rust</figcaption>");
    expect(words(html)).toContain("fn main() {}");
  });
});

describe("a notebook", () => {
  it("shows its cells in order, numbered, in its language", async () => {
    const html = await notebook([{ cell_type: "markdown", source: ["# Ti", "tle"] }, code(["import os\n", "os.getcwd()"])]);
    expect(html.indexOf("<h1>Title</h1>")).toBeLessThan(html.indexOf("[3]"));
    expect(words(html)).toContain("import os\nos.getcwd()");
    expect(html).toContain("<figcaption>Python</figcaption>");
    expect(await notebook([code("x <- 1")], "R")).toContain("<figcaption>R</figcaption>");
    expect(await notebook([code("%%bash\nls")])).toContain("<figcaption>Shell</figcaption>");
    expect(await notebook([code("%%time\nx")])).toContain("<figcaption>Python</figcaption>");
  });
  it("shows what the cells gave, the richest form first", async () => {
    const data = { "text/plain": "<Figure>", "image/png": "aGk=\n" };
    const html = await notebook([
      code("a", [
        { output_type: "stream", name: "stdout", text: ["one\n", "<two>"] },
        { output_type: "display_data", data },
        { output_type: "execute_result", data: { "text/plain": "x", "text/html": "<table></table>" } },
        { output_type: "error", ename: "E", evalue: "v", traceback: ["\u001b[0;31mZeroDivisionError\u001b[0m: no"] },
      ]),
    ]);
    expect(html).toContain("one\n&#60;two&#62;");
    expect(html).toContain('<img src="data:image/png;base64,aGk=" alt="&#60;Figure&#62;">');
    expect(html).toContain('<div class="out"><table></table></div>');
    expect(html).toContain('<pre class="problem">ZeroDivisionError: no</pre>');
  });
  it("finds the pictures a text cell brings along", async () => {
    const cell = { cell_type: "markdown", source: "![a](attachment:my%20pic.png)", attachments: { "my pic.png": { "image/png": "aGk=" } } };
    expect(await notebook([cell])).toContain('src="data:image/png;base64,aGk="');
  });
  it("says so when the file is not one", async () => {
    await expect(notebookPage("{}", String)).rejects.toThrow();
    await expect(notebookPage("<<<<<<< HEAD", String)).rejects.toThrow();
  });
});
