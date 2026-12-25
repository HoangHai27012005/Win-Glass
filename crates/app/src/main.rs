#![windows_subsystem = "windows"]

use std::process::ExitCode;

use pilune::shell::{self, Options};
use pilune_platform::{hooks, install, machine, taskbar};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // Tiến trình đo của thẻ Máy tính: phải rẽ trước khi dựng bất cứ thứ gì.
    if has("--probe") {
        return machine::probe();
    }
    if has(taskbar::KEEP_ARG) {
        taskbar::keep_places();
        return ExitCode::SUCCESS;
    }
    // Claude Code, Codex hoặc Antigravity gọi để báo trạng thái.
    if let Some(at) = args.iter().position(|a| a == "--hook") {
        return hooks::relay(args.get(at + 1).map_or("", String::as_str));
    }
    if has("--go-cai") {
        return install::uninstall_cli(has("--im-lang"));
    }
    if has("--restore") {
        pilune_platform::procs::restore_quiet_windows();
        return taskbar::restore();
    }
    if has("--bar") {
        return shell::run(Options { take_over: !has("--khong-an-taskbar"), check: has("--check") });
    }
    taskbar::guard(&["--bar"])
}
