# Contributing to Pilune

Use Windows 11 with the MSVC Rust toolchain and Windows SDK. See [build instructions](README.md#build-from-source). Keep unrelated changes separate. Include a reproduction or failing test, the checks you ran, and any checks that still need Windows hardware. Use synthetic data for screenshots.

## Code layout

- `crates/core` holds state, settings, messages and widget logic.
- `crates/platform` reads Windows state and implements workers, storage and service clients.
- `crates/ui` lays out, paints and hosts native windows.
- `crates/app` connects the event loop, views and effects.
- `crates/clean` builds the executable used for elevation and the optional scheduled helper. See [SECURITY.md](SECURITY.md).
- `crates/setup` builds the installer. Installation and removal operations live in `platform/src/install.rs`.

Follow **Event → App::on → Effect**. The shell queues a platform event as `Msg::Event`. `App::on(now, msg)` updates state and returns effects. The shell dispatches them. Send slow work to a worker and return results through events. Keep display keys stable and avoid waking the UI for unchanged data.

## Checks

```powershell
cargo test -p pilune-core
cargo clippy --workspace --all-targets -- -D warnings
cargo deny --locked check licenses
cargo test --workspace
```

Install cargo-deny with `cargo install cargo-deny --locked` if needed. Run the full suite in a disposable Windows session. Some tests use real windows, hardware, temporary Registry entries or Credential Manager. The [Windows job](.github/workflows/ci.yml) lists desktop and device exclusions by name and reason. Review ignored tests individually before running them. Never include personal logs or real credentials in a fixture.

## Code conventions

Explain each unsafe block with an immediately preceding `// SAFETY:` comment covering the relevant lifetime, ownership, thread or API requirements. Existing comments are mainly Vietnamese. Vietnamese and English are both welcome.

Keep both languages together and resolve them when building the view. In core import from `crate` instead of `pilune_core`.

```rust
use pilune_core::{t, tf};
let title = t!("Đang tải", "Loading");
let n = 5;
let remaining = tf!("Còn {n} phút", "{n} min left");
```

Keep IDs, config keys, filenames and matching logic independent of display language. Search should recognize both languages. Test language changes in a separate test process if toggling the global flag.

## Tóm tắt tiếng Việt

Đọc [hướng dẫn dựng](README.vi.md). Tách trạng thái trong core, giao diện trong app và ui, việc chậm trong platform. Sự kiện đi qua `App::on` rồi trả về hiệu ứng. Viết bài thử tái hiện, chạy các lệnh trên và ghi rõ phần chưa kiểm tra. Dùng phiên Windows riêng cho bộ thử đầy đủ. Mỗi khối unsafe cần chú thích `// SAFETY:`. Dùng `t!` và `tf!` cho nhãn Việt và Anh, giữ nguyên mã định danh. Chấp nhận chú thích bằng cả hai ngôn ngữ.
