export const worktreeVi = {
  toggle: "Làm trên nhánh riêng",
  hint: "Agent làm trong bản sao riêng của dự án (git worktree), không đụng thư mục chính. Xong thì bấm Gộp vào nhánh chính.",
  deleteNote: (b: string) => `Chat này làm trên nhánh ${b}. Xóa chat sẽ gỡ worktree và nhánh; nếu nhánh còn việc chưa gộp, Cascade sẽ hỏi lại.`,
  merge: "Gộp vào nhánh chính",
  merging: "Đang gộp…",
  mergeTitle: (b: string) => `Gộp ${b} vào nhánh chính của dự án (fast-forward nếu được). Nhánh phải commit hết trước.`,
  merged: { ff: "Đã gộp (fast-forward).", merge: "Đã gộp bằng merge commit.", nothing: "Không có commit mới để gộp." } as Record<string, string>,
  branchTitle: (b: string) => `Chat làm trên nhánh ${b}`,
};
