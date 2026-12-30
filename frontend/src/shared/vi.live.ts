export const viLive = {
  running: "Đang chạy", queued: "Đang xếp hàng", waiting: "Đang chờ worker",
  stalled: "Có thể đang treo: một bước hoặc khoảng im lặng quá 10 phút",
  stop: "Dừng", stopping: "Đang dừng…", stopWorker: (role: string) => `Dừng worker ${role}`,
  stopFailed: "Không dừng được worker. Hãy thử lại.",
  skills: "Skill đã dùng", read: "Đã đọc", assigned: "Được giao",
  source: { kit: "Kit", workspace: "Dự án", plugin: "Plugin", custom: "Tùy chỉnh" },
};
