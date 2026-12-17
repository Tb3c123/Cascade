import DOMPurify from "dompurify";
import hljs from "highlight.js/lib/core";
import bash from "highlight.js/lib/languages/bash";
import css from "highlight.js/lib/languages/css";
import diff from "highlight.js/lib/languages/diff";
import javascript from "highlight.js/lib/languages/javascript";
import json from "highlight.js/lib/languages/json";
import python from "highlight.js/lib/languages/python";
import rust from "highlight.js/lib/languages/rust";
import sql from "highlight.js/lib/languages/sql";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import yaml from "highlight.js/lib/languages/yaml";
import { Marked, type Token, type Tokens, type TokensList } from "marked";
import { fileLinkHtml, hrefToFileRef, parseFileRef } from "./fileRefs";

export type MdSegment =
  | { kind: "html"; html: string }
  | { kind: "code"; lang: string; file?: string; rawCode: string; highlightedHtml: string };

const LANGS = { bash, css, diff, javascript, json, python, rust, sql, typescript, xml, yaml };
for (const [name, def] of Object.entries(LANGS)) hljs.registerLanguage(name, def);

const ALIASES: Record<string, string> = {
  ts: "typescript",
  js: "javascript",
  sh: "bash",
  shell: "bash",
  zsh: "bash",
  html: "xml",
  yml: "yaml",
  rs: "rust",
  py: "python",
  jsonc: "json",
  patch: "diff",
};

const md = new Marked({
  gfm: true,
  renderer: {
    // Bảng tự cuộn ngang trong khối, không làm tràn trang (DESIGN.md §7).
    table: (header: string, body: string) =>
      `<div class="md-table"><table><thead>${header}</thead><tbody>${body}</tbody></table></div>`,
    // Trả false = dùng cách dựng mặc định của marked.
    codespan: (text: string) => {
      const ref = parseFileRef(text);
      return ref ? fileLinkHtml(ref, `<code>${text}</code>`) : false;
    },
    link: (href: string, _title: string | null | undefined, text: string) => {
      const ref = hrefToFileRef(href);
      // Bỏ thẻ <a> do codespan tạo bên trong để không lồng liên kết.
      const inner = text.replace(/<\/?a\b[^>]*>/g, "");
      if (ref) return fileLinkHtml(ref, inner);
      // DOMPurify vẫn lọc href ở bước sau.
      return inner === text ? false : `<a href="${href.replace(/"/g, "%22")}">${inner}</a>`;
    },
  },
});

DOMPurify.addHook("afterSanitizeAttributes", (node) => {
  if (node.tagName !== "A") return;
  if (node.hasAttribute("data-file-link")) return;
  node.setAttribute("target", "_blank");
  node.setAttribute("rel", "noopener noreferrer");
});

const clean = (html: string): string => DOMPurify.sanitize(html);

function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

export function highlightCode(code: string, lang: string): string {
  const name = ALIASES[lang.toLowerCase()] ?? lang.toLowerCase();
  const html = hljs.getLanguage(name)
    ? hljs.highlight(code, { language: name, ignoreIllegals: true }).value
    : escapeHtml(code);
  return clean(html);
}

const FILE_NAME = /^[\w@./-]*[\w-]\.[a-z][a-z0-9]{0,9}$/i;

/** Ngôn ngữ và tên tệp của khối code: lấy từ dòng ```ts:src/a.ts, ```ts title="a.ts", hoặc chú thích đầu khối. */
export function codeMeta(info: string, code: string): { lang: string; file?: string } {
  const titled = /(?:title|file(?:name)?)=["']?([^"'\s]+)/i.exec(info)?.[1];
  const [head = "", ...rest] = info.trim().split(/\s+/);
  const [first = "", ...after] = head.split(":");
  const firstIsFile = first.includes(".") && FILE_NAME.test(first);
  const lang = firstIsFile ? (first.split(".").pop() ?? "") : first;
  const comment = /^\s*(?:\/\/|#|--|\/\*|<!--)\s*(?:file:\s*)?(\S+)\s*(?:\*\/|-->)?\s*$/i.exec(code.split("\n", 1)[0] ?? "")?.[1];
  const file = [titled, firstIsFile ? first : undefined, after[0], rest[0], comment].find((f) => f && FILE_NAME.test(f));
  return { lang, file };
}

// Tách code fence thành segment riêng để React dựng CodeBlock (nút Sao chép) mà vẫn an toàn XSS.
export function splitMarkdownBlocks(src: string): MdSegment[] {
  const tokens: TokensList = md.lexer(src);
  const out: MdSegment[] = [];
  let group: Token[] = [];
  const flush = () => {
    if (group.length === 0) return;
    const list = Object.assign([...group], { links: tokens.links }) as TokensList;
    const html = clean(md.parser(list));
    if (html.trim()) out.push({ kind: "html", html });
    group = [];
  };
  for (const t of tokens) {
    if (t.type === "code") {
      flush();
      const c = t as Tokens.Code;
      const { lang, file } = codeMeta(c.lang ?? "", c.text);
      out.push({ kind: "code", lang, file, rawCode: c.text, highlightedHtml: highlightCode(c.text, lang) });
    } else {
      group.push(t);
    }
  }
  flush();
  return out;
}
