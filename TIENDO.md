# Tiến độ

## Dự định cho 0.5.0
- Đổi đơn vị trong ô tìm: gõ `5 km to mi`, `70 kg to lb` ra số luôn, không cần mạng.
- Live Activities: Island hiện tiến độ tải hay chép file của app nào báo tiến độ cho Windows. Số này Obar đã đọc để vẽ lên biểu tượng.
- Kéo Island lên để thu gọn (mặc định có, không cần bật):
  - Nhấn giữ, kéo lên khoảng 12 px thì thu. Không được tính là bấm mở bảng.
  - Thu xong, rê chuột không bung lại trong 5 giây. Thông báo và hẹn giờ vẫn hiện.
  - Hết 5 giây mà chuột còn ở mép trên thì chưa bung; phải đưa ra rồi vào lại.
  - Bấm thẳng vào vạch mỏng thì mở ngay, kể cả trong 5 giây đó.
  - Kéo ảnh hay file trên Island ra app khác vẫn như cũ.
- Island tự thu nhanh hơn khi chuột rời đi: thu nhỏ vùng giữ (`near_top` trong `app.rs`, đang sâu 70 đến 150 px, dò mỗi 0,4 giây).
- Hoàn tác khi xóa: bảng tạm, việc cần làm, thông báo. Hiện "Đã xóa 14 mục · Hoàn tác" khoảng 6 giây, không hỏi lại trước khi xóa.
- Màn hình chào thêm một bước làm thử: đưa chuột xuống mép dưới để gọi thanh, và kéo Island lên để thu gọn.
- Mỗi trang Cài đặt có nút "Về mặc định", kèm hoàn tác.
- Menu Cài đặt chia 3 nhóm: Giao diện, Tính năng, Hệ thống. Đổi tên trang "Nội dung Island" thành "Island".
- Start: cài đặt nhanh thu còn một hàng, bấm mũi tên mới bung đủ.
- Mỗi thứ một tên: "Bảng tạm" (thay "Mục đã lưu"), "Ghim" (thay "Lưu" ở bảng tạm), "Tệp" (thay "tập tin", "file").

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
