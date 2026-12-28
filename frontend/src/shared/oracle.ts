// Lỗi 409 `protected_oracle:` từ máy chủ: bỏ mã kỹ thuật, giữ câu tiếng Việt.
const TAG = "protected_oracle:";

export function oracleText(message: string): string {
  const at = message.indexOf(TAG);
  return at < 0 ? message : message.slice(at + TAG.length).trim();
}

/** `null` nếu lỗi không phải do lớp bảo vệ OracleAgent. */
export function oracleNotice(error: unknown): string | null {
  const message = error instanceof Error ? error.message : "";
  return message.includes(TAG) ? `🛡️ Đã chặn xóa. ${oracleText(message)}` : null;
}
