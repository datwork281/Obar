<div align="center">

<img src="obar.svg" width="112" alt="Logo Obar: chữ O màu cam có chiếc lá">

# Obar

Trước đây tên là Orangebar.

**Thanh tác vụ mới cho Windows 11: gọn, mượt, có Dynamic Island và lời bài hát.**

[![Bản mới nhất](https://img.shields.io/github/v/release/datwork281/Obar?label=b%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t&color=FF7A14)](https://github.com/datwork281/Obar/releases/latest)
![Windows 11](https://img.shields.io/badge/Windows%2011-64--bit-2E8B45)
![Giấy phép](https://img.shields.io/badge/gi%E1%BA%A5y%20ph%C3%A9p-GPL--3.0-555)

[**Tải về**](https://github.com/datwork281/Obar/releases/latest) · [Tính năng](#tính-năng) · [Phím tắt](#phím-tắt) · [Hỏi đáp](#hỏi-đáp) · [English](#english)

<img src="screenshot.png" width="960" alt="Các phần của Obar: Island hiện giờ và ngày, Island hiện lời bài hát, và thanh tác vụ">

<sub>Từ trên xuống: Island lúc rảnh, Island khi Spotify đang hát, và thanh tác vụ. Ảnh ghép từ ảnh chụp thật.</sub>

</div>

---

Obar thay thanh tác vụ của Windows 11 bằng một thanh kính nổi, kèm Dynamic Island ở cạnh trên màn hình. App viết bằng Rust, chỉ có một file chạy, không cần quyền quản trị. Thoát app thì thanh tác vụ Windows trở lại ngay.

## Mục lục

- [Cài đặt](#cài-đặt)
- [Tính năng](#tính-năng)
- [Phím tắt](#phím-tắt)
- [Tùy biến](#tùy-biến)
- [Cập nhật](#cập-nhật)
- [Gỡ cài đặt](#gỡ-cài-đặt)
- [Hỏi đáp](#hỏi-đáp)
- [Quyền riêng tư](#quyền-riêng-tư)
- [Giới hạn đã biết](#giới-hạn-đã-biết)
- [Tự build từ mã nguồn](#tự-build-từ-mã-nguồn)
- [Giấy phép và ghi công](#giấy-phép-và-ghi-công)

## Cài đặt

**Cần có:** Windows 11, bản 64-bit (x64).

1. Mở [trang tải về](https://github.com/datwork281/Obar/releases/latest).
2. Tải file `Obar-Setup-….exe`.
3. Chạy file đó và làm theo các bước. Bạn có thể chọn khởi động cùng Windows và đặt biểu tượng ngoài màn hình nền.

> [!NOTE]
> App chưa có chữ ký số, nên Windows có thể hiện cảnh báo SmartScreen. Chỉ tải từ trang này. Nếu tin tưởng nguồn tải, bấm **Thông tin thêm → Vẫn chạy**.

| File trong mỗi bản | Dùng để làm gì |
|---|---|
| `Obar-Setup-….exe` | Bộ cài. Dành cho người cài lần đầu. |
| `obar.exe` | Chính app. Chức năng tự cập nhật tải file này. |
| `obar-source-….zip` | Mã nguồn của bản đó. |

## Tính năng

### Thanh tác vụ

- Tự ẩn và nổi trên cửa sổ, không làm cửa sổ đổi cỡ. Chạm mép màn hình để gọi thanh ra.
- Cũng có thể chỉ ẩn khi bị cửa sổ che, hoặc luôn hiện.
- Biểu tượng phóng to khi rê chuột. Kéo để đổi chỗ.
- Kéo tệp thả lên một ứng dụng để mở tệp bằng ứng dụng đó.
- Rê chuột lên ứng dụng để xem trước cửa sổ và điều khiển nhạc.
- Góc phải có ứng dụng chạy nền, ngày giờ, cài đặt nhanh và nút hiện màn hình nền.
- Số chưa đọc và tiến độ tải hiện trên biểu tượng. Bấm phải để thấy việc hay dùng và tệp gần đây.
- Màn hình ảo ngay trên thanh: bấm số để đổi, lăn chuột để qua lại.
- Có thể cho mỗi cửa sổ một nút có tên.
- Hiện được trên nhiều màn hình.

### Dynamic Island

Island cho bạn biết việc đang diễn ra:

- Bài hát đang phát, ưu tiên Spotify kể cả khi đang tạm dừng.
- Thông báo, mức âm lượng, hẹn giờ, sự kiện sắp tới. Bảng thông báo của Windows không hiện chồng lên.
- Nhiều tin tới cùng lúc thì lần lượt hiện, tin của cùng một người gom thành một kèm số đếm. Hết giờ tập trung hay không làm phiền thì có một dòng cho biết bạn lỡ những gì.
- Nhắc lịch trước 10 phút và lúc bắt đầu, có nút nhắc lại sau 5 phút. Lịch bạn tự ghi được nhắc cả khi đang tập trung hay không làm phiền.
- Thông báo của Telegram và các ứng dụng tự vẽ thông báo.
- Ô trả lời tin nhắn: rê chuột vào thông báo, gõ rồi Enter. Có khi thông báo Windows của ứng dụng đó có ô trả lời. Trong danh sách thông báo cũng có nút trả lời.
- Mã đăng nhập trong tin nhắn: bấm một lần để chép.
- Ảnh chụp màn hình: kéo thẳng vào ứng dụng khác.
- Tệp bạn kéo lên để tạm, chờ kéo sang ứng dụng khác.
- Tiến độ tải và chép tệp, với ứng dụng có báo tiến độ cho Windows.

Island cũng báo thay cho hệ thống, kèm nút bấm ngay tại chỗ:

- **Micrô và camera:** ứng dụng nào vừa dùng. Một cái bấm là tắt micrô với mọi ứng dụng, bấm lại để bật.
- **Ổ USB:** mở, hoặc tháo an toàn. Tháo sau cũng được: bấm chuột phải vào thanh.
- **Ứng dụng không phản hồi:** chờ, hoặc đóng hẳn. Đóng hẳn phải bấm hai lần vì phần chưa lưu sẽ mất.

Muốn cất Island đi thì nhấn giữ và kéo nó lên. Trong 5 giây sau đó, rê chuột không làm nó bung ra; bấm vào mép trên thì mở ngay.

Khi che tab hay nút của cửa sổ, Island thu thành một vạch mỏng. Rê chuột vào vạch để bung ra. Bài mới hay thông báo vẫn hiện vài giây rồi tự ẩn.

Bấm vào Island để mở bảng chính, hoặc nhà hát khi đang có nhạc. Bảng chính có trình phát nhạc, hẹn giờ, chế độ tập trung, việc cần làm và bảng tạm.

### Nhạc và lời bài hát

- Bấm vào bài hát trên Island để mở nhà hát: bìa lớn, nút điều khiển và âm lượng riêng của ứng dụng phát nhạc. Dùng được với mọi ứng dụng hiện trong ô điều khiển nhạc của Windows.
- Khi có nhạc, viền sáng chạy quanh Island theo màu ảnh bìa. Tắt được trong **Cài đặt → Island**.
- Có lời cho Spotify và các ứng dụng nhạc cho biết độ dài bài. YouTube và trình duyệt thì bật thêm trong **Cài đặt → Nhạc và lời**. Bấm một câu để nhảy tới đó. Lời lệch nhịp thì chỉnh được cho từng bài.
- Lời chạy theo nhạc kiểu karaoke, ngay trên Island hoặc trên thanh.
- Lời lấy từ [LRCLIB](https://lrclib.net). Bài nào ở đó không có lời thì app cũng không có.

### Start và tìm kiếm

- Ghim ứng dụng hay dùng lên đầu, kéo để xếp lại hoặc gom thành thư mục.
- Ứng dụng xếp theo chữ cái trong một lưới đều, bấm chữ ở cột bên phải để nhảy tới. Kèm mục mở gần đây. Mục gỡ cài đặt, trợ giúp nằm trong menu chuột phải của ứng dụng.
- Cài đặt nhanh nằm ngay trong Start: Mạng, Wi-Fi, Bluetooth, Âm thanh, độ sáng và âm lượng có phần trăm. Bình thường chỉ hiện một hàng, bấm mũi tên để mở đủ.
- Tìm ứng dụng, tệp, cài đặt và web. Dòng đầu cho biết Enter sẽ làm gì. Gõ `%appdata%` hay `tải xuống` để mở thư mục.
- Tìm tệp trên mọi ổ đĩa. Tệp hay mở lên đầu, rồi tới tệp mới sửa. Gõ `downloads\báo cáo` để chỉ tìm trong thư mục đó. Danh sách tên tệp chỉ nằm trên máy bạn.
- Có [Everything](https://www.voidtools.com) đang chạy thì Obar dùng luôn.
- Gõ phép tính để ra kết quả, hoặc `5 km to mi` để đổi đơn vị.
- Lệnh nhanh: `timer 10` để hẹn giờ 10 phút; `yt`, `gh`, `wiki`, `maps` kèm từ khóa để tìm ở YouTube, GitHub, Wikipedia, Google Maps.

### Cài đặt nhanh và lịch

- Mạng, Wi-Fi, Bluetooth, đầu ra âm thanh, âm lượng từng ứng dụng, độ sáng.
- Yên tĩnh, tập trung, sáng/tối, chụp hình, bộ chọn màu, đèn đêm.
- Lịch nằm ngay phía trên. Gõ câu như `bữa trưa 13:00` để thêm việc.
- Nối được với lịch khác qua địa chỉ `.ics`. Bản tải gần nhất nằm trên máy, nên lịch và thời tiết hiện ngay khi mở app.

### Hiệu ứng cửa sổ

- Hiệu ứng khi thu nhỏ và mở lại cửa sổ.
- Hai kiểu: **Nảy** và **Lướt**. Tắt được, chỉnh được tốc độ.

### Bảng tạm và chuyển cửa sổ

- <kbd>Win</kbd>+<kbd>V</kbd> mở những gì bạn đã chép: chữ, ảnh, tệp. Có tìm kiếm, ghim và phân loại. Xóa nhầm thì bấm **Hoàn tác** trong 6 giây.
- <kbd>Alt</kbd>+<kbd>Tab</kbd> hiện hình cửa sổ. Gõ chữ để lọc, bấm <kbd>Delete</kbd> để đóng cửa sổ.

## Phím tắt

| Phím | Việc |
|---|---|
| <kbd>Win</kbd> | Start và tìm kiếm |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd>, <kbd>0</kbd> | Mở hoặc chuyển tới ứng dụng trên thanh |
| <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Mở cửa sổ mới của ứng dụng đó |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Chuyển qua các cửa sổ của ứng dụng đó |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Menu của ứng dụng đó |
| <kbd>Win</kbd>+<kbd>T</kbd> | Đi dọc thanh bằng bàn phím |
| <kbd>Win</kbd>+<kbd>X</kbd> | Menu công cụ Windows |
| <kbd>Win</kbd>+<kbd>A</kbd> | Cài đặt nhanh |
| <kbd>Win</kbd>+<kbd>N</kbd> | Thông báo |
| <kbd>Win</kbd>+<kbd>B</kbd> | Ứng dụng chạy nền |
| <kbd>Win</kbd>+<kbd>V</kbd> | Những gì đã chép |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | Âm thanh |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Chuyển cửa sổ |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Mở kết quả tìm kiếm với quyền quản trị |
| <kbd>Esc</kbd> | Đóng bảng đang mở |

Muốn trả phím nào về cho Windows, vào **Cài đặt → Phím tắt**.

## Tùy biến

Mở Cài đặt bằng nút ở góc trái của thanh. Trang này có ô tìm kiếm, và mỗi trang có nút **Về mặc định**.

| Mục | Chỉnh được gì |
|---|---|
| **Màu và chữ** | Bộ màu, sáng/tối, màu nhấn, độ trong suốt, kiểu chữ, hiệu ứng cửa sổ |
| **Vị trí và thanh** | Vị trí, cách ẩn, cỡ biểu tượng, Thùng rác, bảng nổi |
| **Island** | Giờ, ngày, thời tiết, pin, câu của bạn, cỡ, độ bo tròn, nền đen, tiến độ tải, micrô, ổ USB, ứng dụng không phản hồi |
| **Nhạc và lời** | Chỗ hiện lời, giữ Island khi đang hát, màu theo ảnh bìa |
| **Bảng chính** | Hẹn giờ, bảng tạm, việc cần làm, lịch, độ dài phiên tập trung |
| **Start và tìm kiếm** | Số cột, cài đặt nhanh trong Start, tìm tệp, tệp gần đây |
| **Thông báo** | Không làm phiền, tự bật theo giờ, mã đăng nhập, ảnh chụp màn hình |
| **Thời tiết và lịch** | Thành phố, địa chỉ lịch |

Có tám bộ màu sẵn: Cam, Đại dương, Rừng xanh, Oải hương, Than chì, Hoa đào, Nắng sớm, Theo hình nền. Bạn cũng lưu được bộ màu của mình.

Giao diện có tiếng Việt và tiếng Anh. Cài đặt nằm ở `%LOCALAPPDATA%\Obar\config.toml`, sửa tay được.

## Cập nhật

1. Khi có bản mới, Island sẽ báo.
2. Bấm vào để xem có gì mới, rồi bấm **Cập nhật ngay**.
3. App tải bản mới, kiểm tra mã SHA-256, thay file rồi tự mở lại.

Không có gì được cài khi bạn chưa bấm. Nếu bản mới không khởi động được, app tự quay về bản cũ.

Muốn kiểm tra ngay hoặc tắt việc tìm bản mới, vào **Cài đặt → Giới thiệu**. Bản 1.0.1 trở về trước chưa có chức năng này: hãy tải bộ cài và chạy đè lên một lần. Cài đặt của bạn được giữ nguyên.

Xem các thay đổi ở [trang phát hành](https://github.com/datwork281/Obar/releases).

## Gỡ cài đặt

Vào **Cài đặt Windows → Ứng dụng → Ứng dụng đã cài đặt → Obar → Gỡ cài đặt**. App sẽ hỏi bạn muốn giữ hay xóa cài đặt và ghi chú.

## Hỏi đáp

<details>
<summary><b>Thanh tác vụ Windows không hiện lại thì làm sao?</b></summary>

Bình thường nó tự trở lại, kể cả khi Obar bị lỗi, vì có một tiến trình nhỏ canh việc này. Nếu vẫn chưa thấy, bấm <kbd>Win</kbd>+<kbd>R</kbd> và chạy:

```
"%LOCALAPPDATA%\Programs\Obar\obar.exe" --restore
```

</details>

<details>
<summary><b>Bài hát không có lời?</b></summary>

Lời lấy từ LRCLIB, nơi cộng đồng đóng góp. Có thể ở đó chưa có bài này, hoặc tên bài khác với tên họ lưu. Với trình duyệt, Obar chỉ hiện lời khi độ dài khớp trong khoảng 3 giây.

</details>

<details>
<summary><b>Không thấy thông báo trong Island?</b></summary>

Windows phải cho phép Obar đọc thông báo. Vào **Cài đặt → Thông báo** trong app và làm theo dòng nhắc ở đó.

</details>

<details>
<summary><b>Hiệu ứng không chạy?</b></summary>

Kiểm tra **Cài đặt Windows → Trợ năng → Hiệu ứng hình ảnh → Hiệu ứng hoạt hình**. Khi mục đó tắt, Obar cũng không chạy hiệu ứng.

</details>

<details>
<summary><b>Thử mà không thay thanh tác vụ được không?</b></summary>

Được. Thoát Obar rồi chạy `obar.exe --try`. App chạy cạnh thanh tác vụ Windows và không chiếm phím nào.

</details>

<details>
<summary><b>Các lệnh khác</b></summary>

| Lệnh | Việc |
|---|---|
| `obar.exe` | Chạy app, hoặc mở cài đặt nếu app đang chạy |
| `--try` | Chạy thử cạnh thanh tác vụ Windows |
| `--quit` | Thoát app |
| `--restore` | Trả lại thanh tác vụ Windows |
| `--install` / `--uninstall` | Cài / gỡ |
| `--version` | Xem phiên bản |

</details>

Gặp lỗi khác? [Mở một issue](https://github.com/datwork281/Obar/issues), ghi phiên bản Obar, phiên bản Windows và cách làm lỗi xuất hiện lại. Có ảnh thì càng tốt.

## Quyền riêng tư

Obar không có tài khoản, không theo dõi và không gửi thống kê. Ghi chú, bảng tạm và cài đặt nằm trên máy bạn, trong `%LOCALAPPDATA%\Obar`. Bảng tạm được mã hóa theo tài khoản Windows của bạn.

App chỉ kết nối mạng cho những việc sau:

| Việc | Gửi gì, tới đâu | Mặc định |
|---|---|---|
| Lời bài hát | Tên bài và ca sĩ, tới LRCLIB | Bật |
| Lời cho trình duyệt | Tên video và tên kênh đang phát dài từ 45 giây tới 15 phút, tới LRCLIB | Tắt |
| Tìm bản mới | Câu hỏi về bản mới nhất, tới GitHub | Bật |
| Thời tiết | Tên và tọa độ thành phố bạn chọn, tới Open-Meteo | Tắt |
| Lịch `.ics` | Yêu cầu tới địa chỉ bạn thêm | Tắt |
| Đóng góp GitHub | Tên người dùng bạn nhập, tới GitHub | Tắt |

Tắt hết bằng một công tắc: **Cài đặt → Quyền riêng tư → Kết nối mạng**. Lời bài hát và tìm bản mới cũng có công tắc riêng ở đó.

Tìm kiếm web mở trong trình duyệt của bạn. Bảng tạm bỏ qua những gì trình quản lý mật khẩu đánh dấu là riêng tư, và tắt được trong **Cài đặt → Quyền riêng tư**. Chữ trong ảnh đã chép do Windows đọc ngay trên máy, có công tắc riêng ở đó.

## Giới hạn đã biết

- Chỉ chạy trên Windows 11 x64. Không có bản 32-bit và ARM64.
- <kbd>Win</kbd>+<kbd>Tab</kbd> vẫn là của Windows.
- Khi cửa sổ chạy với quyền quản trị đang ở trước, phím <kbd>Win</kbd> và <kbd>Alt</kbd>+<kbd>Tab</kbd> hoạt động như Windows gốc.
- Truyền chỉ mở trang tương ứng của Windows.

## Tự build từ mã nguồn

Mã nguồn đi kèm mỗi bản trong file `obar-source-….zip`. Cần [Rust](https://rustup.rs) 1.90 trở lên và Visual Studio C++ Build Tools.

```powershell
cargo build --release -p smooth-shell
```

File chạy nằm ở `target\release\obar.exe`. Để tạo bộ cài, cài thêm [NSIS](https://nsis.sourceforge.io) rồi chạy:

```powershell
makensis installer\obar.nsi
```

| Thư mục | Nội dung |
|---|---|
| `crates/shell` | App: thanh, Island, Start, cài đặt |
| `crates/platform` | Phần nói chuyện với Windows: cửa sổ, âm thanh, nhạc, mạng |
| `crates/core` | Phần xử lý không cần Windows, có kiểm thử |
| `crates/compose` | Vẽ kính, chữ, bóng và chuyển động |
| `crates/motion`, `crates/shapes` | Lò xo chuyển động, màu và hình |
| `installer` | Bộ cài NSIS |

Tên `smooth` trong mã là của dự án gốc và được giữ lại.

## Giấy phép và ghi công

Obar là phần mềm tự do theo [GNU GPL phiên bản 3](https://www.gnu.org/licenses/gpl-3.0.html). Bạn được dùng, sửa và chia sẻ. Nếu phát hành bản đã sửa, bạn cũng phải kèm mã nguồn theo cùng giấy phép.

Dự án này có được nhờ:

- **[Smooth](https://github.com/fursonek/smooth)** của fursonek và các cộng sự, GPL-3.0. Obar là bản sửa đổi từ Smooth.
- **[Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian)** của Ayoub-Yone, MIT. Hiệu ứng cửa sổ lấy từ đây.
- **[Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro)**, **[Inter](https://github.com/rsms/inter)**, **[Nunito](https://github.com/googlefonts/nunito)**, **[Lexend](https://github.com/googlefonts/lexend)**, **[Montserrat](https://github.com/JulietaUla/Montserrat)**, SIL OFL 1.1, các font chữ của app.
- **[LRCLIB](https://lrclib.net)** cho lời bài hát, **[Open-Meteo](https://open-meteo.com)** cho thời tiết (CC BY 4.0).
- **[vietnamese-provinces-database](https://github.com/ThangLeQuoc/vietnamese-provinces-database)** và **[vietnam-address-database](https://github.com/quangtam/vietnam-address-database)** (MIT) cho địa danh Việt Nam.

Obar là dự án độc lập, không liên quan đến Microsoft, Spotify, Apple hay dự án Smooth.

---

## English

**Obar** replaces the Windows 11 taskbar with a floating glass bar and a Dynamic Island at the top of the screen. It is written in Rust, is a single program file and needs no administrator rights. Quit it and the Windows taskbar is back at once.

- **Island:** music with a stage of its own, karaoke lyrics, notifications, timers, login codes and screenshots. It also tells which app uses the microphone, and can silence it for all; opens and ejects USB drives; and ends programs that do not respond.
- **Start:** apps by letter, recent items, search and quick settings in one place.
- **Windows:** pop and glide animations with adjustable speed.
- **Look:** eight colour sets, your own colours, transparency and an island you put together yourself.
- **Languages:** Vietnamese and English.

**Install:** get `Obar-Setup-….exe` from the [latest release](https://github.com/datwork281/Obar/releases/latest). It needs 64-bit Windows 11. The program is not code-signed, so SmartScreen may warn you. Later versions are offered inside the app and installed only when you click.

**Licence:** GPL-3.0. Based on [Smooth](https://github.com/fursonek/smooth) by fursonek and its contributors, with window animations from [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) (MIT). Not connected with Microsoft.
