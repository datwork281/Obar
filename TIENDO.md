# Tiến độ

## 0.2.2 (31-12-2026), chưa phát hành
**Đã làm**
- NVIDIA: biểu tượng thuộc `nvcontainer.exe`, không phải NVIDIA App, nên không biết mở gì. Nay có bảng `background::stands_for`; menu của Obar có thêm "Mở …".
- Intel: mỗi lần nghe `TaskbarCreated`, app Intel thêm biểu tượng số mới mà quên xóa số cũ.
- Đọc ứng dụng chạy nền theo luật chung, không theo từng app: so với Windows mỗi 6 giây, tìm cái mới mỗi 20 giây, bản lặp chỉ hiện một, ghim đi theo app khi đổi số, icon câm mở app cùng thư mục. Xem `docs/DESIGN.md`.

**Đã kiểm**
- App giả với Windows thật: đổi số khi được hỏi (hiện 1), mất mà không báo (biến mất sau 8 giây), câm và đổi số (tìm lại sau 10 giây), tự giấu (vẫn giấu). Intel thật luôn 1.
- 300 chuỗi sự kiện ngẫu nhiên trong test.
- 449 test qua, 19 bị bỏ qua. Clippy và fmt sạch.

**Chưa kiểm**
- Bấm thật vào biểu tượng NVIDIA trên thanh.
- App tự giấu biểu tượng rồi hiện lại đúng lúc Obar lỡ tin: phải chờ nó báo lần nữa.

## 0.2.1 (30-12-2026), đã phát hành
**Đã làm**
- Ứng dụng chạy nền: nhớ qua `background.json` (`core/background.rs`), hỏi Explorer cho ứng dụng im lặng (`platform/tray_find.rs`), hình thay thế, biểu tượng hai màu kiểu cũ, tên khi không có mô tả.
- Win+B luôn hiện hàng ứng dụng chạy nền (`State::background_asked`).
- Lịch trên cài đặt nhanh cao cố định (`home::CALENDAR_H`). Danh sách: cả tháng. Dòng thời gian, hoặc đang xem chi tiết một việc: một tuần. Màn hình thấp: luôn một tuần.
- So với taskbar Windows: Win+0, bấm giữa vào ứng dụng chạy nền, menu chuột phải của đồng hồ và âm thanh/mạng, chú thích khi rê chuột, dấu đang dùng vị trí.
- Giây trên đồng hồ của thanh (`general.seconds`, `Tick::Clock`, chỉ vẽ lại phần trạng thái).
- Giờ thành phố khác (`core/clocks.rs`, tối đa 3): trên lịch, trong chú thích của đồng hồ. Giờ mùa hè do Windows tính. Màn hình thấp thì chỉ còn trong chú thích.
- Nút của ứng dụng dưới hình xem trước: đã có từ trước nhưng đọc trượt ứng dụng gửi hình bằng danh sách ảnh. Nay đọc được (`thumbs::counted`, `marks::pictures`).

**Đã kiểm**
- Máy thật: Windows giữ 9 biểu tượng, cách cũ thấy 5, cách mới đủ 9 (`probe tray`). Tắt rồi mở lại thì 5 ứng dụng có menu hiện lại ngay.
- Xem hình bảng cài đặt nhanh hai kiểu, Win+B, menu.
- Desktop ẩn: bấm nút đổi kiểu lịch, 35 ngày thành 7 ngày rồi trở lại, mép trên và mép dưới của bảng đứng yên.
- Desktop ẩn: thêm London bằng cách gõ trong Cài đặt, bảng vẫn giữ cỡ khi có giờ thành phố. Hiện giây tốn thêm khoảng 0,8% một nhân CPU.
- `cargo run -p smooth-platform --example buttons` trên desktop riêng: ba nút chỉ có hình tới đúng màu, bấm thì ứng dụng nhận đúng số.
- 438 test qua, 19 bị bỏ qua. Clippy và fmt sạch.

**Chưa kiểm**
- Bấm thật vào biểu tượng trên thanh ở chế độ thật, nhất là ứng dụng im lặng; Win+0; chuột giữa; dấu vị trí khi có ứng dụng dùng thật.
- Ứng dụng im lặng chưa có menu riêng cho tới khi nó mở lại lúc Obar đang chạy.

**Taskbar Windows có mà Obar chưa có**
- Không còn mục nào đã biết.

## 0.2.0 (30-12-2026)
Gộp cả việc đã định cho 0.1.1. Hàng "Đã ghim" trong Start: lúc đầu người dùng không muốn, sau đó đổi ý và yêu cầu thêm. Không lấy code của Smooth, chỉ đọc ghi chú phát hành.

**Đã làm**
- Start: danh sách ứng dụng được giữ lại thay vì sắp lại mỗi lần vẽ (150 ứng dụng mất 2,5 ms mỗi lần, ít nhất 3 lần một khung).
- Start, dàn trang lại: lưới đều, tên một dòng, chữ cái ở cột bên phải (`rail`), chữ đang xem sáng lên, nhóm vừa chọn có nền nhẹ. Bỏ kiểu chữ cái đứng giữa hàng vì rối.
- Ghim trong Start: menu chuột phải, kéo xếp lại, thả lên nhau thành thư mục. Dùng lại code ghim và thư mục có sẵn của Smooth. Chưa chọn gì thì hiện các ghim của thanh Windows.
- Sửa kèm: kéo ghim không ăn khi Island ở trên đỉnh; menu chuột phải của ứng dụng trong thư mục và ô gộp bấm không ăn; bỏ khỏi thư mục hoặc xóa thư mục làm mất ghim; ghim chết khi ứng dụng để số phiên bản trong đường dẫn (CapCut) được cập nhật; vị trí báo cho trình đọc màn hình bị cũ sau khi cuộn.
- Cài đặt nhanh: ô "Mạng" chỉ khi cắm dây hoặc máy không có Wi-Fi; bấm thiết bị âm thanh Bluetooth để nối hoặc ngắt; đèn ngủ bật tắt tại chỗ, không được thì mở cài đặt Windows; âm lượng từng ứng dụng ở một chỗ.
- Bảng cài đặt nhanh: lịch lên trên, cài đặt xuống dưới. Lịch co giãn theo số việc, các nút đứng yên.
- Island báo thay cho hệ thống (`Pill::Word`, `app/system.rs`, `views/system.rs`, `core/watch.rs`): micrô và camera, ổ USB (`platform/drives.rs`), ứng dụng không phản hồi. Bấm biểu tượng micrô ở góc cũng tắt bật. Obar bị tắt ngang thì micrô vẫn giữ trạng thái tắt, lần mở sau có dấu báo.
- Thông báo xếp hàng trên Island (`alerts::Line`), gom theo người gửi cả trên Island lẫn trong danh sách, tóm tắt tin lỡ khi hết yên lặng. Nhắc lịch nằm trong danh sách, có nút "5 phút nữa"; lịch tự ghi được nhắc cả khi yên lặng. Nhắc lại chỉ nhớ trong bộ nhớ: tắt Obar trước 5 phút thì mất.
- Quy trình phát hành tự tạo bộ cài và gói mã nguồn, không phải tải lên bằng tay.
- Bỏ cửa sổ "bóng" (`Ghost`) của Windows khỏi thanh khi ứng dụng treo.
- Bấm thông báo: gọi đúng chương trình gửi (`reply::click`), không được thì đưa cửa sổ lên như trước.
- Bảng tạm: `stash.bin` và ảnh khóa bằng DPAPI (`platform/vault.rs`); bỏ qua chữ giống mật khẩu, khóa (`core/secrets.rs`), có công tắc. Danh sách cũ được chuyển sang khi mở. Quay về 0.1.0 thì bản cũ không đọc được danh sách đã khóa.
- Địa danh: `core/places.rs`, dữ liệu 234 KB làm bằng `makeplaces.py`. Nơi đã lưu được đổi tên, tọa độ giữ nguyên.
- Soát lỗi theo Smooth 0.7: hẹn giờ, máy tính, "tối nay", chú thích trong thông báo, liên kết nguy hiểm, Wi-Fi tên có dấu và khóa 64 ký tự, lần nối cũ hủy lần nối mới, tệp cài đặt bị giữ, bảng tạm bận, mã đăng nhập trong lịch sử Windows, Ngủ với Modern Standby, thanh Windows nháy. Tệp tạo đúng lúc bắt đầu theo dõi ổ đĩa không còn bị sót (lỗi của ta, do test lộ ra).
- `app.rs` 3.294 còn 2.653 dòng: tách `app/music.rs`, `app/notes.rs`, `app/hide.rs`; phần quyết định sang `core/appear.rs`, `core/alerts.rs`.
- Dấu cũ của Smooth: bỏ `.github/announce.py` (không ai gọi). Đổi tên lớp cửa sổ vẽ. **Giữ** `SmoothShellHost`, `SmoothShellCall` và mutex `SmoothShell-…`: bản 0.1.0 khi cập nhật tìm đúng tên này, không thấy trong 20 giây là quay về bản cũ. Có test khóa lại.

**Đã kiểm**
- Micrô thật của máy này: tắt, bật, trả về như cũ (test `silences_and_gives_back`, chạy tay). Desktop ẩn: một chương trình treo thật được báo, sống lại thì Island rút, bấm một lần chỉ hỏi, hai lần mới đóng.
- Desktop ẩn, Island ở trên đỉnh: bấm chữ cái, cuộn, bấm lại chữ đó, ghim 4 ứng dụng, kéo đổi chỗ, tạo thư mục, bỏ khỏi thư mục, xóa thư mục, bỏ ghim.
- Desktop ẩn, đang bật Không làm phiền: hai lịch tự ghi lần lượt được nhắc, không đè nhau, bấm "5 phút nữa" thì lời nhắc kia tới lượt.
- 422 test qua, 19 bị bỏ qua. Clippy và fmt sạch. Bộ cài tạo được.
- Desktop ẩn, dữ liệu riêng: `obar.exe` 0.1.0 đã phát hành trao tay cho 0.2.0, không quay lui; bảng tạm mẫu (chữ, ảnh, một mục hỏng) được khóa, tệp cũ mất; "Mỹ Tho, Tiền Giang" thành "Đồng Tháp", tọa độ giữ nguyên.
- Desktop ẩn: gọi và cất Island, xóa và hoàn tác, về mặc định.
- Hỏi thông báo liên tục 10 giây: Windows trên máy này không ghi ổ đĩa. Chốt chặn cho máy bị lỗi thì chưa thấy chạy thật.
- Gọi chương trình của thông báo: thử với một chương trình mẫu trong test.
- Xem hình Start, Cài đặt nhanh, Bluetooth, Âm thanh, Quyền riêng tư, Giới thiệu.

**Chưa kiểm**
- Kéo ghim bằng chuột thật; Start mọc ra từ Island khi Island ở cạnh dưới. Khi Island ở trên đỉnh, thư mục mở ra thay chỗ Start nên không kéo ứng dụng ra ngoài được, phải dùng menu "Bỏ khỏi thư mục".
- Nhiều tin nhắn thật tới cùng lúc, tóm tắt tin lỡ sau khi tắt Không làm phiền, lời nhắc quay lại sau 5 phút: mới có test phần quyết định và xem hình.
- Cắm và tháo ổ USB thật (máy lúc thử không cắm ổ nào), báo micrô và camera khi gọi thật, cắm tai nghe lúc micrô đang tắt.
- Bật tắt đèn ngủ, nối Bluetooth, bấm thông báo Discord thật, kéo ảnh đã khóa sang ứng dụng khác.
- Wi-Fi tên có dấu và khóa 64 ký tự, Ngủ trên máy Modern Standby (máy này dùng S3), nhiều màn hình.
- Chạy bộ cài; tải bản mới từ GitHub ngay trong app; chế độ thật ở bản này, kể cả `taskkill /F`.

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
