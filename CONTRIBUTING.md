# Contributing to Pilune

Thank you for helping. English and Vietnamese are both fine for issues, comments and pull requests.

## Ways to help

- **Try it on your PC** and [report what breaks](https://github.com/JunnDung/pilune/issues/new/choose). Unusual monitors, scaling, laptops and Windows builds are the least tested.
- **Pick a [good first issue](https://github.com/JunnDung/pilune/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).** Leave a comment so nobody does the same work twice.
- **[Write a plugin](docs/plugins.md).** One TOML file, no Rust needed.
- **Translate.** The interface is bilingual, but much of the documentation is still Vietnamese only.

For a large change, open an issue before writing the code. That saves you from building something that will not be merged.

## Set up

You need Windows 11, stable Rust (MSVC), Visual Studio Build Tools with *Desktop development with C++*, and the Windows SDK. The first build needs about 5 GB of free RAM. Use `-j 2` if it runs out.

```powershell
cargo test -p pilune-core                                     # quick, needs no desktop
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                                        # opens test windows
cargo deny --locked check licenses                            # after adding a dependency
```

Some tests use real windows, audio devices, temporary Registry entries or Credential Manager, so run the full suite when you are not using the PC. The [Windows job](.github/workflows/ci.yml) lists the tests that need real hardware.

Running `pilune.exe` hides the Windows taskbar. `pilune.exe --restore` brings it back.

## Find your way

[docs/architecture.md](docs/architecture.md) explains the crates, the path of one click, and the Vietnamese words used in the code.

## Conventions

- Keep one topic per pull request. Leave unrelated code alone.
- Add a test that fails without your change when behavior changes.
- `App::on` changes state and returns effects. Slow work belongs in a worker.
- Put a `// SAFETY:` comment directly above every `unsafe` block.
- Write both languages where text is used:

  ```rust
  use pilune_core::{t, tf};
  let title = t!("Đang tải", "Loading");
  let left = tf!("Còn {n} phút", "{n} min left");
  ```

  If you do not speak Vietnamese, write the English text twice and say so in the pull request.
- Use invented data in tests and screenshots. Never include real logs, names, tokens or notification text.
- Add licence information for new assets. Logos are used only when their owner clearly allows it.

Contributions are licensed under [GPL-3.0-or-later](LICENSE). By taking part you agree to the [code of conduct](CODE_OF_CONDUCT.md).

## Tóm tắt tiếng Việt

Báo lỗi, viết plugin, dịch tài liệu hay sửa mã đều quý. Việc lớn thì mở issue trao đổi trước. Mỗi pull request một chủ đề, kèm bài thử khi đổi hành vi, chữ giao diện viết cả hai ngôn ngữ bằng `t!` và `tf!`, chỉ dùng dữ liệu giả. Lệnh kiểm tra ở phần *Set up*, cấu trúc dự án ở [docs/architecture.md](docs/architecture.md).
