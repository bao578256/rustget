# Changelog

Định dạng theo [Keep a Changelog](https://keepachangelog.com/). Mục mới nhất ở trên cùng; workflow phát hành chèn mục khớp với phiên bản vào mô tả Release.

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
