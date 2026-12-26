# Bật đăng nhập thư cho Pilune

Dành cho người tự dựng Pilune hoặc quản lý bản phát hành. Bạn chỉ cần đăng ký dịch vụ mình muốn dùng. Nếu bản đang dùng đã có nút đăng nhập, hãy vào **Cài đặt → Lịch và thời tiết → Thư → Thêm hòm thư** và chọn nhà cung cấp.

## Outlook, Hotmail và Microsoft 365

1. Đăng nhập [Microsoft Entra](https://entra.microsoft.com/). Nếu có nhiều tổ chức, chọn thư mục bạn được phép đăng ký ứng dụng. Vào **Entra ID → App registrations → New registration**.
2. Đặt **Name** là `Pilune`. Trong **Supported account types**, chọn **Any Entra ID Tenant + Personal Microsoft accounts** (tài khoản ở mọi tổ chức và tài khoản cá nhân). Để trống **Redirect URI** ở bước này rồi chọn **Register**. Xem [hướng dẫn đăng ký của Microsoft](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app).
3. Trong **Overview**, chép **Application (client) ID**. Giữ lại để điền vào `microsoft_client_id` bên dưới. Bỏ qua **Object ID** và **Directory (tenant) ID**.
4. Vào **Manage → Authentication → Add a platform → Mobile and desktop applications**. Nhập chính xác `http://localhost` vào ô địa chỉ chuyển hướng tuỳ chỉnh, chọn **Configure** rồi lưu. Pilune tự chọn cổng khi đăng nhập. [Microsoft hướng dẫn dùng localhost với trình duyệt hệ thống](https://learn.microsoft.com/en-us/entra/identity-platform/scenario-desktop-app-configuration). Không tạo client secret.
5. Mở **API permissions → Add a permission → Microsoft Graph → Delegated permissions**. Tìm và chọn `Mail.ReadBasic`, `User.Read` và `offline_access`, bỏ qua quyền đã có. Bấm **Add permissions**. Không cần cấp quyền đọc nội dung hay gửi thư. Nếu tổ chức yêu cầu quản trị viên phê duyệt, gửi họ danh sách trên. Xem [cách thêm quyền](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-configure-app-access-web-apis) và [quyền tối thiểu để liệt kê thư](https://learn.microsoft.com/en-us/graph/api/user-list-messages?view=graph-rest-1.0).

Pilune dùng [mã uỷ quyền và PKCE](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow) qua `/common`. Quyền `User.Read` giúp xác định hòm thư của người vừa đăng nhập. Quyền `offline_access` giúp làm mới phiên khi bạn đã đóng trình duyệt.

## Gmail và Google Workspace

1. Vào [Google Cloud Console](https://console.cloud.google.com/), mở danh sách dự án ở đầu trang, chọn **New project**, đặt tên `Pilune`, bấm **Create** rồi chọn đúng dự án vừa tạo.
2. Mở [Gmail API](https://console.cloud.google.com/apis/library/gmail.googleapis.com), chọn **Enable**. Nếu đã có nút **Manage** thì API đã bật. Xem [hướng dẫn bắt đầu của Gmail](https://developers.google.com/workspace/gmail/api/quickstart/python).
3. Vào **Google Auth Platform → Branding → Get started**. Điền tên ứng dụng và email hỗ trợ, chọn **Next**. Trong **Audience**, chọn **External** để cho phép tài khoản Gmail cá nhân. Điền email liên hệ, đọc và xác nhận chính sách rồi bấm **Continue → Create**. Nếu đã thiết lập, kiểm tra lại **Branding** và **Audience**.
4. Trong **Audience → Test users**, bấm **Add users**, nhập những địa chỉ Google được phép thử, rồi bấm **Save**. Trong **Data Access → Add or remove scopes**, tìm hoặc nhập đúng `https://www.googleapis.com/auth/gmail.metadata`, chọn quyền đó, bấm **Update** rồi **Save**. Xem [cách đặt màn hình đồng ý và quyền truy cập](https://developers.google.com/workspace/guides/configure-oauth-consent).
5. Vào **Clients → Create client**. Chọn **Application type → Desktop app**, đặt tên `Pilune Windows` rồi chọn **Create**. Kiểu Desktop dùng địa chỉ cục bộ `http://127.0.0.1:<cổng>/` do Pilune chọn. Bạn không phải điền cổng hay tạo trang web. Xem [OAuth cho ứng dụng Desktop](https://developers.google.com/identity/protocols/oauth2/native-app).
6. Chép **Client ID** và **Client secret** của cùng ứng dụng ngay khi tạo. Nếu tải JSON, lấy hai trường `installed.client_id` và `installed.client_secret`. Đây là cặp định danh của ứng dụng Desktop, có thể đọc được từ bản dựng. Không dùng thông tin của ứng dụng web hoặc của người khác.

**Giới hạn của Google.** [Gmail xếp quyền đọc tiêu đề vào nhóm restricted](https://developers.google.com/workspace/gmail/api/auth/scopes). Ở chế độ **External → Testing**, Google cho thêm tối đa 100 người thử và quyền này hết hạn sau 7 ngày, kể cả mã làm mới. Khi phát hành công khai, hãy hoàn tất xét duyệt. Ứng dụng chưa được duyệt có thể hiện cảnh báo và bị giới hạn tổng cộng 100 người dùng mới. Xem [đối tượng sử dụng](https://support.google.com/cloud/answer/15549945?hl=en) và [cảnh báo ứng dụng chưa xác minh](https://support.google.com/cloud/answer/7454865?hl=en). Nếu tài khoản cho phép, có thể dùng [mật khẩu ứng dụng](https://support.google.com/accounts/answer/185833?hl=vi).

## Điền mã vào Pilune

Nhấn **Win+R**, nhập `%APPDATA%\Pilune`, nhấn **Enter**, mở `config.toml` bằng Notepad. Tìm dòng `[thu]` và thêm các dòng cần dùng ngay bên dưới. Nếu chưa có `[thu]`, thêm cả nhóm ở cuối file. Giữ nguyên danh sách `hop` đang có. Thay phần trong dấu nháy bằng giá trị đã chép, bỏ dòng của dịch vụ chưa đăng ký.

```toml
[thu]
microsoft_client_id = "Application (client) ID của Microsoft"
google_client_id = "Client ID của Google Desktop"
google_client_secret = "Client secret của Google Desktop"
```

Lưu file, mở lại mục **Thư** và chọn dịch vụ. Khi tự biên dịch có thể đặt các biến môi trường `PILUNE_MICROSOFT_CLIENT_ID`, `PILUNE_GOOGLE_CLIENT_ID`, `PILUNE_GOOGLE_CLIENT_SECRET` trước khi chạy Cargo. Mỗi dòng trong file cấu hình được ưu tiên hơn biến tương ứng lúc biên dịch. Giá trị `""` tắt mã có sẵn.

Khi thiếu một trong hai giá trị Google, Gmail mở thẳng hướng dẫn tạo mật khẩu ứng dụng. Khi thiếu mã Microsoft, Outlook thông báo bản này chưa bật đăng nhập. Không dán mật khẩu hòm thư, mã truy cập hay mã làm mới vào file cấu hình.
