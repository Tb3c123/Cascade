// Chữ của dải mốc chặng.
// biome-ignore format: từ điển gom theo dòng
export const segmentVi = {
  line: (n: number, start: number, end: number) => `Đã làm mới phiên CLI · Chặng #${n} (tin ${start}–${end}) đã lưu chỉ mục`,
  open: "Xem chặng", close: "Ẩn chặng",
  reason: "Lý do", cli: "CLI", time: "Thời gian", title: "Chủ đề chính", files: "Tệp", commits: "Commit",
  reasons: { heavy: "Ngữ cảnh đầy", stale: "Nghỉ lâu", turns: "Nhiều lượt", new_session: "Phiên CLI mới" } as Record<string, string>,
  hint: "Agent tự tra cứu phần cũ qua",
} as const;
