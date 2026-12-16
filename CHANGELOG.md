# Changelog

Định dạng theo [Keep a Changelog](https://keepachangelog.com/). Mục mới nhất ở trên cùng; workflow phát hành chèn mục khớp với phiên bản vào mô tả Release.

## [0.3.4] - 2026-12-16

### Thêm mới
- Hộp thoại "Tải tập tin" trước khi tải: thông tin file (tên, dung lượng, hỗ trợ tải tiếp, MIME, ổ trống), chọn thư mục + thư mục gần đây, danh mục (nhớ thư mục theo danh mục), thư mục riêng, ghi chú, "Tải sau". Mở khi dán một link file hoặc khi extension bắt tải.
- Hộp thoại "Tải xong": dung lượng, thời gian, tốc độ trung bình, đường dẫn, Mở / Mở thư mục / Sao chép đường dẫn / Giải nén .zip, "Không hiện lại". Cả hai hộp thoại bật/tắt được trong Cài đặt.
- Extension hiển thị tiếng Việt mặc định (có mục chọn ngôn ngữ), tên và mô tả tiếng Việt.

### Sửa lỗi
- Báo "chưa cài" yt-dlp/FFmpeg dù đã cài: tìm thêm ở thư mục cạnh exe, AppData, winget/scoop/chocolatey…; hiện đường dẫn tìm thấy trong Cài đặt; chờ lâu hơn khi yt-dlp khởi động chậm.

## [0.3.3] - 2026-12-16

### Thêm mới
- Tiện ích trình duyệt làm lại theo kiểu Prism: popup có trạng thái kết nối, công tắc bắt tải xuống, tự phát hiện media trên trang, nút "Tất cả liên kết / ảnh / video" (chọn rồi gửi), nút "Mở RustGet".
- Nút "Tải xuống" nổi trên video; trang cài đặt (loại file, MIME, kích thước tối thiểu, phím bỏ qua, chất lượng, cookie, cổng).
- Chỉ bắt các tải xuống khớp danh sách đuôi file hoặc MIME thay vì mọi thứ.
- App: lệnh `/show` cho tiện ích đưa cửa sổ lên trước; `/ping` trả thêm thư mục tải và số kết nối.

## [0.3.2] - 2026-12-15

### Sửa lỗi
- Không tải lại link đã tải xong trước đó (file còn trên ổ đĩa): hiện thông báo kèm nút "Tải lại". Link từ extension trình duyệt vẫn luôn được nhận.

### Thêm mới
- Nút "Hủy tất cả" (hủy mọi tác vụ chưa xong, xóa dữ liệu tải dở) và "Xóa tất cả" (xóa sạch danh sách, giữ file đã tải), có hộp xác nhận.

## [0.3.1] - 2026-12-14

### Sửa lỗi
- Tải video trên Windows báo "invalid utf-8 sequence": ép yt-dlp xuất UTF-8 và đọc đầu ra an toàn với byte không hợp lệ.

### Thêm mới
- Tải danh sách phát (playlist) YouTube: hộp thoại chọn/bỏ chọn từng video, chọn chất lượng, lưu vào thư mục riêng.

## [0.3.0] - 2026-12-14

### Thêm mới
- Màn hình chào ở lần mở đầu tiên: kiểm tra yt-dlp / FFmpeg và hỏi tải nếu thiếu, tải tiện ích trình duyệt từ GitHub và mở trang tiện ích của Chrome, Edge, Cốc Cốc, Brave, Opera, Vivaldi, Chromium.
- Kiểu giao diện OmniGet (trang chủ dán liên kết, menu phẳng, Cài đặt dạng trang); có thể chuyển sang kiểu Prism trong Cài đặt → Giao diện.
- Phát hiện và cập nhật: tự kiểm tra bản mới trên GitHub khi mở ứng dụng, nút "Cập nhật ngay" (Windows portable/setup, Linux AppImage).
- Thêm nhiều liên kết cùng lúc (mỗi dòng một liên kết).

## [0.2.0] - 2026-12-14

### Thêm mới
- Giao diện mới: thanh bên có danh mục, danh sách dạng bảng, hộp thoại Thêm liên kết và Cài đặt.
- Tùy chọn giao diện: chế độ Tối / Đen sâu / Sáng, màu chủ đạo, hình nền (độ mờ, độ tối). Áp dụng sau khi khởi động lại.
- Dán hoặc kéo thả liên kết vào cửa sổ để thêm tải xuống.

## [0.1.1] - 2026-12-13

### Sửa lỗi
- yt-dlp: sửa lỗi "Requested format is not available" khi tải YouTube (không còn ép User-Agent trình duyệt; nếu bộ chọn định dạng không khớp thì tự thử lại với lựa chọn mặc định của yt-dlp).

## [0.1.0] - 2026-12-12

### Thêm mới
- Tải đa luồng kiểu IDM: 1 đến 64 luồng mỗi tập tin, tiếp tục khi gián đoạn, tự thử lại.
- Tải video/âm thanh qua yt-dlp (tự cài yt-dlp, chọn chất lượng, MP3/M4A, FFmpeg tùy chọn).
- Hàng đợi, tạm dừng/tiếp tục, theo dõi clipboard, torrent/magnet.
- Tiện ích Chromium (Chrome, Edge, Cốc Cốc, Brave, Opera): nhận tải xuống của trình duyệt, menu chuột phải, tải video của trang.
- Giao diện tiếng Việt và English, chạy nền ở khay hệ thống.
- Chế độ portable: tên tập tin chứa `portable` hoặc có tập tin `portable.txt` cạnh app thì dữ liệu nằm trong `RustGetData`.
- Bản phát hành: Windows 64/32-bit (setup + portable), Linux x64/ARM64 (AppImage, deb, rpm, portable tar.gz).
