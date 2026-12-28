# Tiến độ

## 0.3.0 (29-12-2026), chưa phát hành
Đi tiếp từ 0.2.0 (GPL-3.0). Lần đầu build bằng MSVC trên Windows thật.

**Đã làm**
- Quy tắc 7 của SPEC: công tắc "Kết nối mạng" chặn mọi kết nối ở `platform/web.rs`; công tắc riêng cho lời bài hát, tìm nhạc, tìm bản mới.
- Sửa: thoát Obar mà mã thoát là 0xC000000D, tiến trình canh tưởng là crash nên mở lại app.
- Test không còn ghi vào thư mục dữ liệu Obar thật. Test tìm tệp không còn cần quyền quản trị.
- Clippy sạch, đã chạy `cargo fmt`.
- Bộ cài dùng stub x86, vì NSIS cho Windows không có stub 64-bit.

**Đã kiểm trên Windows 11**
- 367 test qua, 15 test bị bỏ qua (`#[ignore]`, phải chạy tay).
- `--try`, dữ liệu riêng: tắt mạng thì không có kết nối nào; bật thì có một kết nối tới GitHub. Mỗi bản đo một lần khoảng 37 giây, CPU 0,3 đến 0,7% của một nhân.
- `--quit` trả mã 0.

**Chưa kiểm**
- Chế độ thật (ẩn taskbar, phím Win) và `taskkill /F`: lúc làm đang có Obar 0.1.0 chạy trên máy.
- Chạy bộ cài, gỡ, cập nhật từ bản cũ.
- Thử tay từng tính năng ở giai đoạn 1 đến 6. Mới chỉ thấy có trong code và README.

## Đối chiếu SPEC
| Giai đoạn | Code | Thử tay |
|---|---|---|
| 0 Rủi ro | có | chưa |
| 1 Thanh cơ bản | có | mới chạy `--try` |
| 2 Thay taskbar gốc | có | chưa |
| 3 Thông báo | có | chưa |
| 4 Start và tìm kiếm | có | chưa |
| 5 Cài đặt nhanh | có | chưa |
| 6 Island và nhạc | có | chưa |
| 7 Cài, gỡ, cập nhật | có | mới tạo được bộ cài |
