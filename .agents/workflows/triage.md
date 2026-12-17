# Idea & Bug Triage Gate (`triage.md`)

## 1. Idea Assessment Gate (Bắt buộc trước `.ai/PLAN.md` cho dự án / tính năng mới)
1. Tạo `.ai/ASSESS.md` (`<= 25` dòng) trả lời đủ 4 mục:
   - **Bài toán & Người dùng:** Giải quyết vấn đề gì, cho ai?
   - **Phạm vi MVP (In / Out-of-scope):** Làm gì và **KHÔNG** làm gì ở bản đầu?
   - **Rủi ro & Ràng buộc kỹ thuật:** Phụ thuộc, hiệu năng, bảo mật, cổng/container?
   - **Tiêu chí nghiệm thu (AC):** Chỉ số hoặc test cụ thể chứng minh đạt yêu cầu.
2. **OSS Benchmark (Chỉ chạy nếu là tính năng lạ / phức tạp — dùng skill `oss-benchmark`):**
   - Giao `agy` (`--stage plan`, **cấm** giao `codex` và **cấm** chạy cho CRUD đơn giản) so sánh 2–3 repo GitHub (`Kiến trúc | License MIT/Apache-2.0 vs GPL | Trade-offs`, `<= 15` dòng) để chọn **Dùng thư viện / Adapt pattern** thay vì tự viết lại.
3. Chốt đúng **1 Verdict** ở cuối `.ai/ASSESS.md`:
   - `GO`: Đủ rõ → được phép lập `.ai/PLAN.md`, chia thẻ Kanboard và code.
   - `NEEDS-CLARIFICATION`: Thiếu dữ liệu → **DỪNG**, hỏi PO tối đa 3 câu rồi mới đi tiếp.
   - `KILL`: Trùng lặp / không khả thi → dừng, không code.

## 2. Bug Triage & Verdict Gate (Bắt buộc khi sửa lỗi)
1. **Trước khi sửa:** Khoanh vùng `root cause` (`file:line`) và viết/chạy test tái hiện lỗi trước (`reproduce`).
2. **Sau khi sửa:** Chạy test tái hiện + `/verify` (`pre_tool_guard`, `ruff`, `unittest/pytest`).
3. **Chốt Verdict** vào `.ai/REVIEW.md` và comment Kanboard (`<= 5` dòng):
   - `VERIFIED`: Test tái hiện pass + không phát sinh lỗi mới.
   - `PARTIAL`: Đã vá triệu chứng chính nhưng còn edge-case hoặc cảnh báo.
   - `FAILED`: Vẫn lỗi → tối đa 2 vòng retry rồi gắn `blocked` và báo PO.
