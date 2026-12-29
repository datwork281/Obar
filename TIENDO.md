# Tiến độ

## Dự định cho 0.1.1
Dọn code, làm sau khi phát hành 0.1.0. Người dùng không thấy gì đổi. Làm từng phần, test qua mới sang phần sau. Không viết lại từ đầu.
- Chia nhỏ `crates/shell/src/app.rs` (3.274 dòng): tách nhạc, thông báo, ẩn hiện thanh ra file riêng.
- Thêm test cho `shell` (24.000 dòng, 57 test; `core` 10.000 dòng, 213 test): dời phần tính toán sang `core` rồi viết test ở đó.
- Dọn dấu cũ của Smooth: `.github/announce.py` còn trỏ về kho và ảnh của Smooth; tên cửa sổ ngầm còn là `SmoothShell` (`win.rs`, `guard.rs`). Đổi tên cửa sổ thì phải thử nâng cấp từ 0.1.0, vì bản mới tìm bản cũ qua tên này.
- Giữ nguyên: tên `smooth-*` trong code, ghi công Smooth, GPL-3.0.

## Dự định cho 0.2.0
Ý lấy từ ghi chú phát hành Smooth 0.7.0 và 0.7.1. Tự viết; muốn lấy code của Smooth thì hỏi trước và giữ ghi công.
- Bấm thông báo mở đúng cuộc chat (Discord và nhiều app Electron). Nay Obar chỉ mở đúng chỗ khi thông báo có liên kết hoặc app tự vẽ thông báo; còn lại chỉ đưa cửa sổ lên. Phần gọi app để trả lời tin (`platform/reply.rs`) dùng lại được.
- Bảo vệ bảng tạm: mã hóa danh sách và ảnh trên ổ theo tài khoản Windows, và không nhớ chữ trông như mật khẩu hay khóa API (có công tắc). Danh sách cũ phải đọc được sau khi nâng cấp.
- Địa danh Việt Nam sau sáp nhập trong phần chọn nơi xem thời tiết (`towns` ở `core/feeds.rs` và `shell/jobs.rs`). Dự báo lấy theo tọa độ nên không sai, chỉ tên nơi chưa ổn: Open-Meteo đã có tỉnh mới nhưng nhiều tên mất dấu ("Lam Dong", "Bac Ninh") và thiếu phường mới ("Tam Thắng", "Phường Sài Gòn").
  - Để sẵn trong Obar danh sách 34 tỉnh thành, 3.321 xã phường kèm tọa độ, ước chừng 100 KB. Nguồn: `ThangLeQuoc/vietnamese-provinces-database` (MIT; tên từ Cục Thống kê, ranh giới từ sapnhap.bando.com.vn). Tọa độ là điểm giữa ranh giới, tính một lần bằng script để trong repo. Ghi công trong `NOTICE.md`.
  - Tìm trong danh sách này trước: gõ không dấu vẫn ra, không cần mạng. Nơi ngoài Việt Nam vẫn hỏi Open-Meteo.
  - Trong Việt Nam chỉ hiện tên mới, đủ dấu; không nơi nào còn hiện tên cũ. Gõ tên cũ (tỉnh, huyện, xã trước sáp nhập) vẫn tìm được, nhưng kết quả là xã phường và tỉnh mới. Nơi cũ nay chia thành nhiều xã phường thì liệt kê để chọn.
  - Cần thêm bảng đổi tên cũ sang mới. Ứng viên: gói `vietnam-address-database` (ghi là MIT, 10.977 dòng mã cũ sang mới); chưa kiểm giấy phép và độ đúng, chưa rõ dung lượng thêm.
  - Nơi đã lưu từ trước: khi nâng cấp thì đổi sang tên mới theo tọa độ, tọa độ giữ nguyên nên dự báo không đổi. Không chắc thì giữ tên và chỉ sửa tỉnh.
- Soát lỗi Smooth vừa sửa, xem Obar có dính không rồi mới sửa. Ưu tiên:
  - Windows ghi ổ đĩa liên tục khi có thông báo.
  - Mất cài đặt, việc cần làm, bảng tạm khi app khác đang giữ file, hoặc khi một mục bị hỏng.
  - Thanh tác vụ Windows nháy ở màn hình thứ hai.
  - Sau đó tới các mục còn lại trong phần "Fixed" của Smooth 0.7.0 và 0.7.1.

## 0.1.0 (29-12-2026), bản phát hành đầu tiên
Kho: `datwork281/Obar`. Số phiên bản đặt lại từ đầu: 0.1.0 này chính là 0.5.0 trong lịch sử git; 0.3.0 và 0.4.0 bên dưới là bản thử, chưa từng phát hành. Máy từng cài bản thử phải cài đè 0.1.0 bằng bộ cài thì mới nhận được các bản sau.

**Đã làm**
- Đủ 10 mục đã định: đổi đơn vị, tiến độ tải trên Island, kéo Island lên để thu, thu nhanh hơn khi chuột rời, hoàn tác khi xóa, bước làm thử ở màn hình chào, "Về mặc định" từng trang, menu Cài đặt 3 nhóm, Start một hàng cài đặt nhanh, thống nhất tên gọi.
- Trang "Giao diện" đổi thành "Màu và chữ", vì "Giao diện" nay là tên nhóm.
- Dọn code: bỏ 5 hàm, 6 khóa cấu hình và 25 dòng chữ không ai dùng. Island chỉ vẽ lại khi tiến độ thật sự đổi.

**Đã kiểm**
- 379 test qua, 16 bị bỏ qua. Clippy và fmt sạch.
- Bản `--try` trên một desktop ẩn, dữ liệu riêng, chuột giả: gọi Island, thu khi chuột rời, kéo lên, khóa 5 giây, phải rời ra rồi vào lại, bấm lệch vài px vẫn mở bảng; xóa và hoàn tác một việc; về mặc định và hoàn tác ở trang Island.
- Vẽ các màn hình mới ra file và xem bằng mắt.
- GitHub tự kiểm tra lần đầu: định dạng, clippy và build qua; test `reads_follows_and_forgets` hỏng vì đọc cả ổ C: không kịp trong 60 giây. Nay test chỉ đọc một thư mục nhỏ; bản đọc cả ổ là test chạy tay. Đã đẩy lên và chạy lại: qua hết, kể cả `shapes` và `shell`.

**Chưa kiểm**
- Tiến độ tải với một lượt tải thật; mới vẽ bằng số mẫu.
- Hoàn tác với bảng tạm và thông báo thật của Windows; mới có test và hình.
- Kéo Island ở chế độ thật bằng chuột thật, và trên nhiều màn hình.
- Chế độ thật ở bản này (thay thanh tác vụ, `taskkill /F`), chạy bộ cài, nâng cấp từ bản cũ.

## 0.4.0 (29-12-2026), chưa phát hành

**Đã làm**
- Bỏ: tìm bài hát (Spotify, Deezer, Apple, ListenBrainz), kết nối Spotify, sao lưu, nhấp giữa để đóng ứng dụng, Brave, DuckDuckGo. `spotify.bin` bị xóa khi mở app.
- Luôn thay thanh tác vụ (trừ `--try`), Island luôn tránh cửa sổ. Khóa cũ trong `config.toml` bị bỏ qua.
- 5 kiểu chữ nằm trong app, chọn bằng ô xem trước. Font được cắt gọn bằng `crates/compose/res/makefonts.py`.
- Viền sáng quanh Island khi có nhạc (`Glass::ring`), do compositor chạy.
- Thời tiết lưu ở `weather.json`, dùng lại tối đa 12 giờ. Lịch: hiện bản lưu trước, tải song song, hỏi "có đổi không" nếu máy chủ hỗ trợ, hỏng thì thử lại sau 1, 2, 5, 10, 30 phút và báo trong Cài đặt.

**Đã kiểm**
- 368 test qua, 16 bị bỏ qua. Clippy và fmt sạch.
- `--try`, dữ liệu riêng: viền chạy đúng mép, đúng màu bìa khi Spotify đang phát; thời tiết và một lịch Google công khai tải được; `spotify.bin` bị xóa; font lạ trong cấu hình không gây lỗi; thoát mã 0.
- Đo một lần 8 giây: GPU của dwm khoảng 1,4% khi có viền, 0,85% khi tắt viền.
- Vẽ ra file hơn 30 màn hình với cả 5 font: chữ giao diện không bị cắt.
- Trả lời 304 của lịch: kiểm bằng máy chủ thử trong test. Google không hỗ trợ, nên lịch Google vẫn tải lại cả file.

**Chưa kiểm**
- Viền tắt khi bấm dừng nhạc, và khi đổi bài (mới xem lúc đang phát và lúc tắt công tắc).
- Bấm chọn font trong app đang chạy.
- Chế độ thật ở bản này (thay thanh tác vụ, `taskkill /F`), chạy bộ cài, nâng cấp từ bản cũ.

## 0.3.0 (29-12-2026), chưa phát hành
Đi tiếp từ 0.2.0 (GPL-3.0). Lần đầu build bằng MSVC trên Windows thật.

**Đã làm**
- Quy tắc 7 của SPEC: công tắc "Kết nối mạng" chặn mọi kết nối ở `platform/web.rs`; công tắc riêng cho lời bài hát, tìm nhạc, tìm bản mới.
- Sửa: thoát Obar mà mã thoát là 0xC000000D, tiến trình canh tưởng là crash nên mở lại app.
- Test không còn ghi vào thư mục dữ liệu Obar thật. Test tìm tệp không còn cần quyền quản trị.
- Clippy sạch, đã chạy `cargo fmt`.
- Bảng có chữ (Cài đặt, Start, ...) tự đậm lên đủ để chữ phụ đạt tương phản 4,5:1 trên mọi nền. Thanh giữ độ trong người dùng chọn, nhưng với giao diện tối thì phần nền sáng phía sau bị chặn trần độ sáng (compositor tự làm, không chụp màn hình).
- Bóng quanh thanh ngắn và nhạt hơn khoảng một nửa; bóng của bảng giữ nguyên.
- Tìm app: chịu một lỗi gõ (đổi chỗ, sai, thiếu, thừa một chữ; chữ đầu phải đúng). App mở từ Obar được nhớ trong `launched.json`, hay mở thì lên trên; chung công tắc với tập tin hay mở.
- Lời nhạc cho app khác Spotify nếu app cho biết độ dài. Trình duyệt mặc định tắt, vì tên video được gửi tới LRCLIB; chỉ nhận lời khớp độ dài trong 3 giây.
- Đọc chữ trong ảnh đã chép bằng `Windows.Media.Ocr` (`platform/read.rs`), để tìm và chép. Windows không có bộ đọc tiếng Việt: ảnh tiếng Việt sai nhiều chữ.
- Bộ cài dùng stub x86, vì NSIS cho Windows không có stub 64-bit.

**Đã kiểm trên Windows 11**
- 377 test qua, 17 test bị bỏ qua (`#[ignore]`, phải chạy tay).
- `--try`, dữ liệu riêng: tắt mạng thì không có kết nối nào; bật thì có một kết nối tới GitHub. Mỗi bản đo một lần khoảng 37 giây, CPU 0,3 đến 0,7% của một nhân.
- `--quit` trả mã 0.
- Chế độ thật, một màn hình, dữ liệu riêng, mỗi cách một lần: `taskkill /F`, `taskkill /F /T` và `--quit`. Cả ba lần taskbar ẩn được, rồi hiện lại sau khoảng 0,1 giây; hiệu ứng thu nhỏ của Windows cũng được trả lại.
- Cài đặt trên cửa sổ trắng, giao diện tối, kính trong nhất: chụp màn hình bản cũ và mới để so, chữ đọc được.
- Thanh trên nền trắng, tối, nửa trắng nửa tối: nền trắng thì đậm lên, nền tối thì màu nền thanh giống hệt bản trước. Kính "Hình nền" cũng đã thử.
- Bản `--try`: gõ `calcualtor` ra Calculator đứng đầu; hai ảnh trong bảng tạm được đọc và lưu; gõ `invoice` ra đúng ảnh, có nút chép chữ.
- Đọc 4 ảnh mẫu: khoảng 0,3 giây mỗi ảnh; tiếng Anh gần đúng hết, tiếng Việt sai nhiều.
- Hỏi LRCLIB thật với tên mẫu của 3 video, 1 bài Zing MP3 và 1 video không phải nhạc: 4 bài có lời, video kia không có.

**Chưa kiểm**
- Lời nhạc khi thật sự đang phát trên YouTube, Zing MP3 hay app khác: mới thử bằng tên và độ dài mẫu.
- Bấm nút chép chữ trong ảnh, và chép một ảnh mới từ app khác khi Obar đang chạy.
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
