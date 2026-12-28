// Lệnh gõ trong Chat chung (`/viec`, `/task`): hàm thuần, tách biệt với menu `/` của CLI.
export interface CommandHint { name: string; hint: string }

const COMMANDS: CommandHint[] = [
  { name: "/viec", hint: "Chuyển tin thành Issue trên Bảng việc" },
  { name: "/task", hint: "Bí danh của /viec" },
];
/** Bỏ dấu tiếng Việt và hoa/thường để `/việc`, `/Viec` đều nhận. */
const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** `/viec …` hoặc `/task …` ở đầu tin → phần sau lệnh; đường dẫn `/mnt/…`, link → `null`. */
export function parseCommand(text: string): { args: string } | null {
  const match = /^\/([\p{L}\p{M}]+)(?=\s|$)/u.exec(text);
  if (!match || !COMMANDS.some((c) => c.name === `/${fold(match[1])}`)) return null;
  return { args: text.slice(match[0].length).trim() };
}

/** Gợi ý lệnh khi đoạn trước con trỏ mới chỉ là `/chữ`; `null` thì không mở popup. */
export function matchCommandMenu(textBeforeCursor: string): CommandHint[] | null {
  const match = /^\/([\p{L}\p{M}]*)$/u.exec(textBeforeCursor);
  if (!match) return null;
  const found = COMMANDS.filter((c) => c.name.startsWith(`/${fold(match[1])}`));
  return found.length ? found : null;
}

/** Dòng đầu thành tiêu đề, phần sau thành mô tả; bỏ `@máy` đã chọn và chép tin gốc đang trả lời. */
export function commandIssue(args: string, mention?: string, original?: { sender_name: string; body: string }) {
  const at = mention && new RegExp(`@${mention.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?: \\(AI\\))?(?=\\s|$)`, "g");
  const [head = "", ...rest] = (at ? args.replace(at, "") : args).trim().split("\n");
  const title = head.replace(/\s+/g, " ").trim();
  const quote = original?.body ? `Từ tin của ${original.sender_name}:\n> ${original.body.replace(/\n/g, "\n> ")}` : "";
  const description = [title.length > 300 ? title : "", rest.join("\n").trim(), quote].filter(Boolean).join("\n\n");
  return { title: title.slice(0, 300), description: description.slice(0, 20000) };
}
