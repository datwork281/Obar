# Tiến độ

## 0.3.0 (29-12-2026), chưa phát hành
Đi tiếp từ 0.2.0 (GPL-3.0). Lần đầu build bằng MSVC trên Windows thật.

**Đã làm**
- Quy tắc 7 của SPEC: công tắc "Kết nối mạng" chặn mọi kết nối ở `platform/web.rs`; công tắc riêng cho lời bài hát, tìm nhạc, tìm bản mới.
- Sửa: thoát Obar mà mã thoát là 0xC000000D, tiến trình canh tưởng là crash nên mở lại app.
- Test không còn ghi vào thư mục dữ liệu Obar thật. Test tìm tệp không còn cần quyền quản trị.
- Clippy sạch, đã chạy `cargo fmt`.
- Bảng có chữ (Cài đặt, Start, ...) tự đậm lên đủ để chữ phụ đạt tương phản 4,5:1 trên mọi nền. Thanh giữ độ trong người dùng chọn, nhưng với giao diện tối thì phần nền sáng phía sau bị chặn trần độ sáng (compositor tự làm, không chụp màn hình).
- Bóng quanh thanh ngắn và nhạt hơn khoảng một nửa; bóng của bảng giữ nguyên.
- Bộ cài dùng stub x86, vì NSIS cho Windows không có stub 64-bit.

**Đã kiểm trên Windows 11**
- 369 test qua, 15 test bị bỏ qua (`#[ignore]`, phải chạy tay).
- `--try`, dữ liệu riêng: tắt mạng thì không có kết nối nào; bật thì có một kết nối tới GitHub. Mỗi bản đo một lần khoảng 37 giây, CPU 0,3 đến 0,7% của một nhân.
- `--quit` trả mã 0.
- Chế độ thật, một màn hình, dữ liệu riêng, mỗi cách một lần: `taskkill /F`, `taskkill /F /T` và `--quit`. Cả ba lần taskbar ẩn được, rồi hiện lại sau khoảng 0,1 giây; hiệu ứng thu nhỏ của Windows cũng được trả lại.
- Cài đặt trên cửa sổ trắng, giao diện tối, kính trong nhất: chụp màn hình bản cũ và mới để so, chữ đọc được.
- Thanh trên nền trắng, tối, nửa trắng nửa tối: nền trắng thì đậm lên, nền tối thì màu nền thanh giống hệt bản trước. Kính "Hình nền" cũng đã thử.

**Chưa kiểm**
- Giao diện sáng trên nền tối: mới kiểm bằng test, chưa nhìn trên màn hình.
- Phím Win ở chế độ thật.
- Khôi phục khi taskbar Windows đặt luôn hiện: máy thử đang đặt tự ẩn. Nhiều màn hình cũng chưa thử.
- Chạy bộ cài, gỡ, cập nhật từ bản cũ.
- Thử tay từng tính năng ở giai đoạn 1 đến 6. Mới chỉ thấy có trong code và README.

## Đối chiếu SPEC
| Giai đoạn | Code | Thử tay |
|---|---|---|
| 0 Rủi ro | có | khôi phục khi bị giết: đạt; thông báo và phím Win chưa |
| 1 Thanh cơ bản | có | ẩn và khôi phục taskbar: đạt; phần còn lại chưa |
| 2 Thay taskbar gốc | có | chưa |
| 3 Thông báo | có | chưa |
| 4 Start và tìm kiếm | có | chưa |
| 5 Cài đặt nhanh | có | chưa |
| 6 Island và nhạc | có | chưa |
| 7 Cài, gỡ, cập nhật | có | mới tạo được bộ cài |
