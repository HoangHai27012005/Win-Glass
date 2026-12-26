# Privacy

Pilune has no telemetry and no account of its own. Settings stay in `%APPDATA%\Pilune`, logs and caches in `%LOCALAPPDATA%\Pilune`, and passwords and API keys in Windows Credential Manager.

## What leaves the PC

Network activity depends on the features and accounts in use. Servers can see your IP address. Requests can include the following data.

- Weather and air quality send city queries or coordinates to Open-Meteo. Public IP lookup uses ipwho.is, latency checks ping 1.1.1.1, and exchange rates use the currency API on jsDelivr.
- Music lookup sends track, artist, album or duration to Apple Music/iTunes and LRCLIB. Wallpaper requests go to the Cleveland Museum of Art and Wallhaven, including their image hosts.
- News and calendars fetch configured RSS/Atom and ICS URLs. Mail connects to your IMAP server with account credentials. Site checks, web searches and downloads contact the selected destinations. Search terms go to the selected engine. Hyperdownload can receive download links and torrents locally.
- GitHub CLI requests pull requests and checks for repositories. Usage integrations invoke local tools such as Claude Code, Codex, Antigravity or T3 Code. Chat passes conversation content to the selected CLI or HTTPS API. Each tool may contact its own provider.
- Plugins send configured fields, API credentials and queries to their endpoints. Sign-in can contact OAuth providers, including Google. Bundled integrations include Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo Payments, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, Instagram, X, Google Analytics, Search Console, YouTube, npm, crates.io, PyPI/PyPI Stats, LeetCode, DeepSeek, OpenRouter, CoinGecko and Twelve Data. Status checks query GitHub, Claude, OpenAI, Cloudflare, npm, Vercel and Supabase. Review [plugin definitions](crates/platform/plugin) before enabling them. Custom plugins can run commands or call MCP servers.

## Tiếng Việt

Pilune không gửi dữ liệu đo đạc và không có tài khoản riêng. Cài đặt nằm trong `%APPDATA%\Pilune`, nhật ký và bộ nhớ đệm trong `%LOCALAPPDATA%\Pilune`, mật khẩu và khoá API trong Windows Credential Manager.

Kết nối phụ thuộc vào tính năng và tài khoản đang dùng. Máy chủ có thể thấy địa chỉ IP của bạn.

- Thời tiết và chất lượng không khí gửi tên nơi tìm kiếm hoặc toạ độ đến Open-Meteo. Tra IP ngoài dùng ipwho.is, đo độ trễ gửi ping đến 1.1.1.1, tỷ giá lấy từ API tiền tệ trên jsDelivr.
- Tra nhạc gửi tên bài, nghệ sĩ, album hoặc thời lượng đến Apple Music/iTunes và LRCLIB. Hình nền lấy từ Bảo tàng Nghệ thuật Cleveland, Wallhaven và máy chủ ảnh của họ.
- Tin và lịch truy cập URL RSS/Atom và ICS đã chọn. Thư dùng thông tin đăng nhập để kết nối máy chủ IMAP. Theo dõi trang web, tìm kiếm và tải file kết nối tới đích bạn chọn. Công cụ tìm kiếm nhận từ khoá. Hyperdownload trên máy có thể nhận liên kết và torrent.
- GitHub CLI hỏi thông tin PR và kiểm tra CI theo kho. Tính năng hạn mức gọi công cụ trên máy như Claude Code, Codex, Antigravity hoặc T3 Code. Trò chuyện gửi nội dung hội thoại đến CLI hoặc API HTTPS đã chọn. Các công cụ này có thể kết nối dịch vụ của họ.
- Plugin gửi trường cấu hình, khoá API và truy vấn đến dịch vụ tương ứng. Đăng nhập có thể kết nối nhà cung cấp OAuth như Google. Plugin đi kèm hỗ trợ Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo Payments, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, Instagram, X, Google Analytics, Search Console, YouTube, npm, crates.io, PyPI/PyPI Stats, LeetCode, DeepSeek, OpenRouter, CoinGecko và Twelve Data. Thẻ trạng thái hỏi GitHub, Claude, OpenAI, Cloudflare, npm, Vercel và Supabase. Xem [cấu hình plugin](crates/platform/plugin) trước khi bật. Plugin tự thêm có thể chạy lệnh hoặc gọi máy chủ MCP.
