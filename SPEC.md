# Obar: đặc tả bản viết mới

## Mục tiêu
Thay hẳn thanh tác vụ và phần vỏ (shell) của Windows 11. Nhẹ, ổn định, gỡ ra là Windows trở lại như cũ.

## Quy tắc bắt buộc
1. Thoát hoặc bị tắt đột ngột (taskkill /F), thanh tác vụ Windows phải trở lại.
2. Mọi cài đặt Windows bị đổi lúc cài đều được lưu giá trị cũ và trả lại khi gỡ.
3. Không cần quyền quản trị.
4. Đứng yên thì CPU gần 0%. Không chạy vòng lặp hỏi liên tục.
5. Chỉ tiếng Việt và tiếng Anh. Mọi chữ trên giao diện nằm trong file ngôn ngữ.
6. Mỗi bản phát hành có changelog cả hai tiếng.
7. Dữ liệu ở trên máy. Kết nối mạng nào cũng ghi rõ và tắt được.

## Nền tảng
Rust, crate `windows`, mục tiêu x86_64-pc-windows-msvc, bộ cài NSIS.

## Cấu trúc
- `core`: xử lý thuần, không gọi Windows, có test.
- `platform`: gọi Windows API. Chỉ nơi này (và `render`) được dùng `unsafe`.
- `render`: vẽ cửa sổ, chữ, hiệu ứng.
- `app`: ghép lại, giao diện.

## Tính năng theo giai đoạn
Xong giai đoạn nào thì dùng được giai đoạn đó.

**0. Thử rủi ro (làm trước, code vứt đi được)**
- Đọc được thông báo của app khác và chặn bảng thông báo của Windows.
- Ẩn thanh tác vụ và trả lại, kể cả khi tiến trình bị giết.
- Bắt phím Win mà không kẹt phím.

**1. Thanh cơ bản:** ghim, app đang mở, bấm để chuyển/thu nhỏ, đồng hồ, khay hệ thống, nhiều màn hình, tự ẩn, tiến trình canh khôi phục.

**2. Thay taskbar gốc:** xem trước cửa sổ, jump list, số chưa đọc, tiến độ, kéo thả file, Win+số, Win+T, Win+X, Alt+Tab, màn hình ảo, nút hiện desktop.

**3. Thông báo:** mọi app về một chỗ, lịch sử, trả lời, không làm phiền theo giờ, chép mã đăng nhập.

**4. Start và tìm kiếm:** app theo chữ cái, gần đây, tìm app/tệp/cài đặt, tệp trên mọi ổ, tệp hay mở lên đầu, dùng Everything nếu có, máy tính nhanh.

**5. Cài đặt nhanh:** mạng, Wi-Fi, Bluetooth, âm thanh từng app, độ sáng, lịch.

**6. Island và nhạc:** đang phát, lời bài hát, hẹn giờ, micro/camera.

**7. Cài, gỡ, cập nhật:** bộ cài, khởi động cùng Windows, tự cập nhật có kiểm SHA-256 và quay về bản cũ nếu lỗi.

## Tiêu chí xong mỗi giai đoạn
`cargo test`, `cargo clippy` sạch; thử tay trên Windows 11 thật theo danh sách; commit; ghi changelog.

## Đã quyết
- Giấy phép: GPL-3.0. Đi tiếp từ Obar 0.2.0, không viết lại từ đầu, nên giữ cấu trúc crate của Smooth.
- Giai đoạn 6 có nằm trong bản đầu không: có, 0.2.0 đã có sẵn.
