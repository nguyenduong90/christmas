# Noel

Hình nền Giáng sinh cho Windows x64 với năm cảnh. Dùng ON/OFF để chuyển ngày và đêm ở cây thông hoặc bật hiệu ứng trên ảnh. Chọn Đổi nền để xem cảnh kế tiếp. Nút Thoát đóng ứng dụng.

## Chạy thử

Mở index.html trong trình duyệt để xem trước. Giữ nguyên vị trí của gallery.js và thư mục gallery.

Để chạy trên desktop, tải Noel.exe trong Releases nếu có. Thoát bản đang chạy trước khi mở bản mới. Máy cần [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). WebView2Loader.dll được nhúng vào EXE và tự trích xuất khi chạy.

## Biên dịch trên Windows x64

Dùng Rust stable cho x86_64-pc-windows-gnu và MinGW-w64. Đưa gcc, dlltool, as và windres vào PATH. Từ thư mục chứa index.html, chạy PowerShell với các lệnh sau.

~~~powershell
Set-Location rust_app
cargo build --release --locked
Copy-Item target\release\ChristmasWallpaper.exe ..\Noel.exe
~~~

Các tệp HTML, JavaScript, ảnh, biểu tượng và bộ nạp được nhúng lúc biên dịch. Sau khi chỉnh sửa cần biên dịch lại. Thư mục app chỉ cần biểu tượng. Không cần dự án C#.

## Chia sẻ

Giải nén gói mã nguồn. Trên GitHub, tạo kho Noel, chọn Upload files và kéo toàn bộ nội dung đã giải nén vào kho, giữ nguyên các thư mục con. Chọn Commit changes. Kiểm tra index.html nằm ở thư mục gốc.

Để chia sẻ bản chạy, vào Releases, tạo bản phát hành với thẻ v1.0.0, đính kèm Noel.exe và chọn Publish release. Chỉ công khai các tài nguyên bạn có quyền phân phối.
