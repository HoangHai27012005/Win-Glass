# Privacy

Pilune has no telemetry and no account of its own. Settings stay in `%APPDATA%\Pilune`, logs and caches in `%LOCALAPPDATA%\Pilune`, and passwords and API keys in Windows Credential Manager.

## What leaves the PC

Network activity depends on the features and accounts in use. Servers can see your IP address. Requests can include the following data.

- Weather and air quality send city queries or coordinates to Open-Meteo. Public IP lookup uses ipwho.is, latency checks ping 1.1.1.1, and exchange rates use the currency API on jsDelivr.
- Music lookup sends track, artist, album or duration to Apple Music/iTunes and LRCLIB. Wallpaper requests go to the Cleveland Museum of Art and Wallhaven, including their image hosts.
- News and calendars fetch configured RSS/Atom and ICS URLs. Site checks, web searches and downloads contact the selected destinations. Search terms go to the selected engine. Hyperdownload can receive download links and torrents locally.
- Mail uses your browser for Google or Microsoft sign-in when configured. Gmail API or Microsoft Graph receives an access token. Pilune keeps access tokens in memory and stores refresh tokens or IMAP passwords in Windows Credential Manager. Removing a Google sign-in also requests revocation. Account addresses and server names are in local settings.
- For other accounts, automatic discovery uses the domain alone in HTTPS and DNS requests. The login and password go to the selected IMAP server over verified TLS. Pilune checks the Inbox on setup and normally every five minutes while the widget is active. It keeps counts and up to eight unread previews per account in memory (sender, subject and date), without fetching message bodies or marking messages read.
- GitHub CLI requests pull requests and checks for repositories. Usage integrations invoke local tools such as Claude Code, Codex, Antigravity or T3 Code. Chat passes conversation content to the selected CLI or HTTPS API. Each tool may contact its own provider.
- Plugins send configured fields, API credentials and queries to their endpoints. Sign-in can contact OAuth providers, including Google. Bundled integrations include Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo Payments, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, Instagram, X, Google Analytics, Search Console, YouTube, npm, crates.io, PyPI/PyPI Stats, LeetCode, DeepSeek, OpenRouter, CoinGecko and Twelve Data. Status checks query GitHub, Claude, OpenAI, Cloudflare, npm, Vercel and Supabase. Review [plugin definitions](crates/platform/plugin) before enabling them. Custom plugins can run commands or call MCP servers.

## Tiếng Việt

Pilune không gửi dữ liệu đo đạc và không có tài khoản riêng. Cài đặt nằm trong `%APPDATA%\Pilune`, nhật ký và bộ nhớ đệm trong `%LOCALAPPDATA%\Pilune`, mật khẩu và khoá API trong Windows Credential Manager.

Kết nối phụ thuộc vào tính năng và tài khoản đang dùng. Máy chủ có thể thấy địa chỉ IP của bạn.

- Thời tiết và chất lượng không khí gửi tên nơi tìm kiếm hoặc toạ độ đến Open-Meteo. Tra IP ngoài dùng ipwho.is, đo độ trễ gửi ping đến 1.1.1.1, tỷ giá lấy từ API tiền tệ trên jsDelivr.
- Tra nhạc gửi tên bài, nghệ sĩ, album hoặc thời lượng đến Apple Music/iTunes và LRCLIB. Hình nền lấy từ Bảo tàng Nghệ thuật Cleveland, Wallhaven và máy chủ ảnh của họ.
- Tin và lịch truy cập URL RSS/Atom và ICS đã chọn. Theo dõi trang web, tìm kiếm và tải file kết nối tới đích bạn chọn. Công cụ tìm kiếm nhận từ khoá. Hyperdownload trên máy có thể nhận liên kết và torrent.
- Thư mở trình duyệt để đăng nhập Google hoặc Microsoft khi đã cấu hình. Gmail API hoặc Microsoft Graph nhận mã truy cập. Pilune giữ mã truy cập trong RAM, lưu mã làm mới hoặc mật khẩu IMAP trong Windows Credential Manager. Khi gỡ hòm thư đăng nhập bằng Google, Pilune cũng yêu cầu Google thu hồi quyền. Địa chỉ hòm thư và tên máy chủ nằm trong cấu hình trên máy.
- Với hòm thư khác, Pilune chỉ dùng tên miền khi dò máy chủ qua HTTPS và DNS. Địa chỉ và mật khẩu được gửi đến máy chủ IMAP đã chọn qua TLS có kiểm tra chứng chỉ. Pilune kiểm tra hộp thư đến khi thêm và thường mỗi 5 phút khi tiện ích hoạt động. Số thư và thông tin tối đa 8 thư chưa đọc mỗi hòm (người gửi, tiêu đề và ngày) chỉ nằm trong RAM. Pilune không tải nội dung hay đánh dấu đã đọc.
- GitHub CLI hỏi thông tin PR và kiểm tra CI theo kho. Tính năng hạn mức gọi công cụ trên máy như Claude Code, Codex, Antigravity hoặc T3 Code. Trò chuyện gửi nội dung hội thoại đến CLI hoặc API HTTPS đã chọn. Các công cụ này có thể kết nối dịch vụ của họ.
- Plugin gửi trường cấu hình, khoá API và truy vấn đến dịch vụ tương ứng. Đăng nhập có thể kết nối nhà cung cấp OAuth như Google. Plugin đi kèm hỗ trợ Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo Payments, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, Instagram, X, Google Analytics, Search Console, YouTube, npm, crates.io, PyPI/PyPI Stats, LeetCode, DeepSeek, OpenRouter, CoinGecko và Twelve Data. Thẻ trạng thái hỏi GitHub, Claude, OpenAI, Cloudflare, npm, Vercel và Supabase. Xem [cấu hình plugin](crates/platform/plugin) trước khi bật. Plugin tự thêm có thể chạy lệnh hoặc gọi máy chủ MCP.
