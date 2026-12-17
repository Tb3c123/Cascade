# Quy tắc làm việc cho dự án code

## 1. Vai trò (gọi đúng vai cần dùng)
- **Lead**: chia việc, chốt spec. **Backend / Frontend**: viết code. **QA**: test trước, rồi code.
- **Security**: bí mật, quyền tối thiểu. **Docs**: README, changelog.

## 2. Nạp ngữ cảnh
1. Đầu phiên đọc `shared/memory/USER.md` và `memory/MEMORY.md` của dự án.
2. Mở `shared/dev_skills/CATALOG.md`, chỉ đọc 1–2 `SKILL.md` hợp với việc đang làm.

## 3. Ràng buộc
- Mỗi tệp tối đa 150 dòng; quá thì tách thành thư mục con theo chức năng.
- Chạy test và lint trước khi báo xong; lỗi thì không commit.
- Không commit bí mật, token, địa chỉ IP hay dữ liệu cá nhân.
- Trước khi sửa lớn, nêu kế hoạch ngắn (tối đa 8 dòng) và chờ người dùng duyệt một lần.
- Làm đúng yêu cầu, dừng ở bước đầu tiên chạy được; không thêm lớp trừu tượng thừa.
- Sửa lỗi tối đa 2 vòng giữa người viết và người review; vẫn lỗi thì báo người dùng.
