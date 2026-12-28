# Obar

Thanh tác vụ và shell thay thế cho Windows 11, viết bằng Rust. Sửa đổi từ Smooth, giấy phép GPL-3.0.

## Thư mục
- `crates/shell`: giao diện (thanh, Island, Start, cài đặt)
- `crates/platform`: gọi Windows API
- `crates/core`: logic thuần, có test; chữ tiếng Việt ở `src/lang/vi.txt`
- `crates/compose`, `motion`, `shapes`: vẽ và chuyển động
- `installer/obar.nsi`: bộ cài
Tên `smooth-*` trong code là tên gốc, giữ nguyên.

## Lệnh
    cargo build -p smooth-shell --profile fast
    target\fast\obar.exe --try        (chạy cạnh taskbar Windows, không chiếm phím)
    target\fast\obar.exe --restore    (trả lại taskbar Windows)
    cargo test --workspace
    cargo clippy --workspace --all-targets
    cargo build --release -p smooth-shell ; makensis installer\obar.nsi

## Quy tắc
- Giữ GPL-3.0, `LICENSE`, `NOTICE.md` và ghi công Smooth. Lấy code nơi khác thì hỏi trước.
- Logic ở `core`, kèm test. `unsafe` chỉ ở `platform`, `compose` và file cửa sổ của `shell`.
- Phần gần taskbar phải sống sót khi bị `taskkill /F`.
- Chỉ tiếng Việt và tiếng Anh. Chữ mới phải có trong `vi.txt`.
- Mỗi bản: tăng số ở `Cargo.toml` và `obar.nsi`, ghi `CHANGELOG.md` và `crates/core/res/changes.{vi,en}.md`.
- File phát hành tên đúng `obar.exe`, nếu không tự cập nhật không thấy.
- Không push, không phát hành khi chưa được bảo.

## Cách làm
- Đọc `docs/DESIGN.md` trước khi sửa lớn. Tìm trước, chỉ đọc đoạn cần.
- Việc lớn: đưa kế hoạch ngắn, chờ đồng ý.
- Xong việc: chạy test, commit, ghi `TIENDO.md`.
- Trả lời tiếng Việt, ngắn.
