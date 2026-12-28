import type { CustomSkillItem } from "./api";

export const skillText = {
  title: "Skills & Plugin", intro: "Quản lý SKILL.md và chọn CLI có thể dùng từng skill.",
  create: "+ Tạo Skill", import: "Nhập từ GitHub", search: "Tìm theo slug hoặc mô tả…",
  valid: "Định dạng hợp lệ", warning: "Cảnh báo Claude-only", edit: "Sửa", remove: "Xóa",
  enabled: "Bật skill", save: "Lưu Skill", cancel: "Hủy", loading: "Đang tải…",
  empty: "Chưa có skill tùy chỉnh.", noMatch: "Không có skill phù hợp.", plugin: "Plugin ngoài (ra mắt ở 0.39.0)",
  index: "Gắn 1 dòng INDEX.md để CLI tự nhận biết skill (ngoài lệnh /slug)",
  error: "Không thể hoàn tất thao tác với Skill.", deleteConfirm: (slug: string) => `Xóa skill “${slug}”?`,
};
export const filterSkills = (items: CustomSkillItem[], query: string) => {
  const q = query.trim().toLocaleLowerCase("vi");
  return q ? items.filter((s) => `${s.slug} ${s.description}`.toLocaleLowerCase("vi").includes(q)) : items;
};
export const skillCompatLabel = (valid: boolean) => valid ? skillText.valid : skillText.warning;
export const defaultSkillContent = (slug = "ten-skill") => `---\nname: ${slug}\ndescription: Mô tả ngắn về skill\n---\n\n# ${slug}\n\nMô tả cách dùng skill này.\n`;
