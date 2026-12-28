# Sửa tiếp Obar bằng Claude Code (giữ GPL-3.0)

## 1. Cài công cụ (PowerShell)
    winget install Git.Git
    winget install Rustlang.Rustup
    winget install Microsoft.VisualStudio.2022.BuildTools
    winget install NSIS.NSIS
    irm https://claude.ai/install.ps1 | iex
Mở "Visual Studio Installer", bấm Modify, chọn "Desktop development with C++".
Đóng rồi mở lại PowerShell. Claude Code cần gói Pro, Max, Team, Enterprise hoặc tài khoản Console.

## 2. Lấy mã nguồn
Giải nén `obar-source-0.2.0.zip` vào `C:\dev\obar`. Chép `CLAUDE.md` vào đó.
    cd C:\dev\obar
    git init ; git add . ; git commit -m "Obar 0.2.0"
Muốn dùng repo GitHub đang có: clone về, xóa hết trừ thư mục `.git`, rồi giải nén vào.

## 3. Build thử
    cargo build -p smooth-shell --profile fast
    target\fast\obar.exe --try
Bản tôi gửi được build chéo từ Linux, chưa build bằng Visual Studio trên Windows.
Nếu lỗi, mở `claude` và dán nguyên văn thông báo lỗi.
`makensis` không nhận lệnh thì chạy bằng đường dẫn đầy đủ: "C:\Program Files (x86)\NSIS\makensis.exe".

## 4. Phiên đầu tiên
    claude
Gõ:
> Chạy cargo test --workspace. Liệt kê test lỗi và nguyên nhân. Chưa sửa gì.
Có 5 test từng lỗi trên môi trường giả lập Windows, trên máy thật có thể khác.

## 5. Mỗi việc sau này
1. `/clear`
2. Bấm Shift+Tab sang chế độ plan, mô tả việc: bấm gì, thấy gì, muốn gì.
3. Duyệt kế hoạch, để nó làm.
4. Thử trên máy, lỗi thì dán thông báo hoặc ảnh chụp.
5. "Chạy test, commit, ghi TIENDO.md."

## 6. Tiết kiệm token
- Một phiên một việc.
- Nêu tên file hoặc tính năng cụ thể.
- `/context` xem đang tốn vào đâu. `/model` đổi model nhỏ cho việc nhỏ.

## 7. Phát hành
Tag `v0.x.y`, tải lên `obar.exe`, bộ cài và zip mã nguồn, chọn "Set as latest".
