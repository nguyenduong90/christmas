# Noel 1.2.1

Hình nền động Giáng sinh cho Windows x64.

## Điều khiển

Cây thông là một cảnh duy nhất. Khi mở ứng dụng, trời sáng, cây đứng yên và nhạc tắt. Nhấn ON để trời chuyển tối, đèn LED sáng dần từ dưới lên, tuyết rơi, lửa trại và nhạc bắt đầu. Nhấn OFF để dừng hiệu ứng và trở lại ban ngày.

Đổi nền giữ trạng thái ON/OFF và chuyển lần lượt qua 5 cảnh.

1. Cây thông Giáng sinh
2. Người tuyết bên hiên
3. Giáng sinh bên hồ
4. Quà dưới tán thông
5. Đêm Bethlehem

Thoát bản cũ từ khay hệ thống trước khi mở Noel-1.2.1.exe. Máy cần [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). Nút Thoát đóng ứng dụng. Mở index.html để xem thử trong trình duyệt.

## Biên dịch

Dùng Rust stable x86_64-pc-windows-gnu và MinGW-w64 trên Windows. Thêm gcc, as, dlltool và windres vào PATH. Từ thư mục chứa index.html, chạy trong PowerShell như sau.

~~~powershell
Set-Location rust_app
cargo build --locked --release
Copy-Item target\release\Noel.exe ..\Noel-1.2.1.exe
~~~

Giữ nguyên cấu trúc thư mục khi đưa lên GitHub. Bản Rust nhúng HTML, JavaScript, ảnh, biểu tượng và WebView2Loader.dll khi biên dịch. Sau khi thay đổi nội dung cần biên dịch lại.
