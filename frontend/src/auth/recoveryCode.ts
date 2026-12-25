// Đọc và tạo tệp Cascade-Recovery-Key.txt (mã dạng XXXX-XXXX-XXXX, không có I, O, 0, 1).
export const RECOVERY_FILE = "Cascade-Recovery-Key.txt";

const CODE = /(?<![A-Z0-9-])[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}(?![A-Z0-9-])/gi;

export function extractRecoveryCodes(text: string): string[] {
  return [...new Set((text.match(CODE) ?? []).map((c) => c.toUpperCase()))];
}

export function extractRecoveryCode(text: string): string | null {
  return extractRecoveryCodes(text)[0] ?? null;
}

export function recoveryFileText(codes: string[]): string {
  return [
    "Cascade - Mã khôi phục truy cập",
    "Mỗi mã chỉ dùng được một lần. Cất tệp này ở nơi an toàn, ngoài máy chủ.",
    "",
    ...codes,
    "",
  ].join("\r\n");
}
