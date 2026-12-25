use super::*;
use crate::repos::{find_in_path, git_dir_of, run_hidden_with_timeout};
use std::{
    env, fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::SystemTime,
};
fn env_dir(k: &str) -> Option<PathBuf> {
    env::var_os(k).map(PathBuf::from)
}
fn children(p: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.metadata()
                .is_ok_and(|m| m.is_dir() && m.file_attributes() & 1024 == 0)
        })
        .map(|e| e.path())
}
fn setting(p: &Path, key: &str) -> Option<PathBuf> {
    use std::io::{BufRead, BufReader};
    for line in BufReader::new(fs::File::open(p).ok()?)
        .lines()
        .map_while(Result::ok)
    {
        if let Some((k, v)) = line.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return Some(v.trim().trim_matches('"').into());
        }
    }
    None
}
pub fn project_ok(p: &Path, name: &str, days: u32, current: Option<&str>, c: &Cancel) -> bool {
    if current.is_some_and(|x| {
        x.eq_ignore_ascii_case(&p.to_string_lossy())
            || fs::canonicalize(x).ok() == fs::canonicalize(p).ok()
    }) {
        return false;
    }
    let Some(g) = git_dir_of(p) else { return false };
    let age = Duration::from_secs(
        86400
            * u64::from(if [30, 60, 90].contains(&days) {
                days
            } else {
                30
            }),
    );
    if !["index", "HEAD", "logs/HEAD"].iter().all(|f| {
        fs::metadata(g.join(f))
            .and_then(|m| m.modified())
            .is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d >= age))
    }) {
        return false;
    }
    let b = p.join(name);
    if !b.is_dir() || fs::symlink_metadata(&b).map_or(true, |m| m.file_attributes() & 1024 != 0) {
        return false;
    }
    match name {
        "target" if !b.join("CACHEDIR.TAG").is_file() && !b.join(".rustc_info.json").is_file() => {
            return false;
        }
        "node_modules" if !p.join("package.json").is_file() => return false,
        ".venv" if !b.join("pyvenv.cfg").is_file() => return false,
        _ => (),
    }
    let Some(git) = find_in_path("git", &["exe"]) else {
        return false;
    };
    let run = |args: &[&str]| {
        run_hidden_with_timeout(
            &git,
            args,
            Some(p),
            &[("GIT_OPTIONAL_LOCKS", "0")],
            Duration::from_secs(4),
            Some(&|| stopped(c)),
        )
    };
    run(&["check-ignore", "--", name]).is_some()
        && run(&["ls-files", "--", name]).is_some_and(|x| x.is_empty())
}
pub fn list(cfg: &Config, repos: Vec<String>, current: Option<&str>, c: &Cancel) -> Vec<Job> {
    let (Some(l), Some(a), Some(h)) = (
        env_dir("LOCALAPPDATA"),
        env_dir("APPDATA"),
        env_dir("USERPROFILE"),
    ) else {
        return vec![];
    };
    let procs = crate::clean::processes().unwrap_or_default();
    let running = |exe: &str| procs.iter().any(|(_, n)| n.eq_ignore_ascii_case(exe));
    let mut jobs = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut add =
        |name: &str, group, default, note: &str, paths: Vec<PathBuf>, kind: Kind, exe: &str| {
            if stopped(c) {
                return;
            }
            let mut roots = vec![];
            for p in paths {
                if let Some(root) = Root::new(&p, name == "File tạm của bạn", &cfg.bo_qua) {
                    if root.path.join(".git").exists()
                        || root.path.join("Cargo.toml").is_file()
                        || root.path.join("package.json").is_file()
                    {
                        continue;
                    }
                    let leaf = |p: &Path| {
                        p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase()
                    };
                    if leaf(&root.path) != leaf(&p)
                        && !matches!(
                            name,
                            "pip"
                                | "Go build"
                                | "uv"
                                | "pnpm"
                                | "Yarn"
                                | "Playwright"
                                | "Puppeteer"
                                | "NuGet"
                                | "Bun"
                        )
                    {
                        continue;
                    }
                    if seen.insert(root.path.clone()) {
                        roots.push(root)
                    }
                }
            }
            if roots.is_empty() && matches!(kind, Kind::Files | Kind::Project(..)) {
                return;
            }
            let id = match &kind {
                Kind::Project(p, _) => format!("repo:{}", p.display()),
                _ => name.into(),
            };
            let note = if !exe.is_empty() && running(exe) {
                format!("{note} · Đóng {name} để dọn được nhiều hơn")
            } else {
                note.to_owned()
            };
            jobs.push(Job {
                row: Row {
                    name: name.into(),
                    group,
                    default,
                    note,
                    id,
                    pending: true,
                    ..Row::default()
                },
                roots,
                kind,
            });
        };
    let temp = env::temp_dir();
    if temp
        .file_name()
        .is_some_and(|x| ["temp", "tmp"].contains(&x.to_string_lossy().to_lowercase().as_str()))
    {
        add(
            "File tạm của bạn",
            0,
            true,
            "An toàn · Cũ hơn 24 giờ",
            vec![temp],
            Kind::Files,
            "",
        )
    }
    add(
        "Ảnh thu nhỏ",
        0,
        true,
        "An toàn · Windows tạo lại",
        vec![],
        Kind::Handler("Thumbnail Cache"),
        "",
    );
    add(
        "Cache shader",
        0,
        true,
        "An toàn · Đồ hoạ",
        ["NVIDIA/DXCache", "NVIDIA/GLCache", "AMD/DxCache"]
            .map(|x| l.join(x))
            .into(),
        Kind::Handler("D3D Shader Cache"),
        "",
    );
    add(
        "Báo lỗi app",
        0,
        true,
        "Mất hẳn · Bản ghi sự cố",
        vec![l.join("CrashDumps")],
        Kind::Handler("Windows Error Reporting Files"),
        "",
    );
    add(
        "Thùng rác",
        0,
        false,
        "Mất hẳn · Tất cả ổ đĩa",
        vec![],
        Kind::Bin,
        "",
    );
    let npm = env_dir("npm_config_cache")
        .or_else(|| setting(&h.join(".npmrc"), "cache"))
        .unwrap_or(l.join("npm-cache"));
    let cargo = env_dir("CARGO_HOME").unwrap_or(h.join(".cargo"));
    let pn = env_dir("PNPM_HOME").unwrap_or(l.join("pnpm"));
    let pip = env_dir("PIP_CACHE_DIR")
        .or_else(|| setting(&a.join("pip/pip.ini"), "cache-dir"))
        .or_else(|| setting(&h.join("pip/pip.ini"), "cache-dir"))
        .unwrap_or(l.join("pip/Cache"));
    let tool = "Tải lại · Cache công cụ";
    if npm.join("_cacache/index-v5").is_dir() {
        add(
            "npm",
            2,
            false,
            tool,
            vec![npm.join("_cacache"), npm.join("_npx")],
            Kind::Files,
            "",
        );
        add(
            "Log npm",
            2,
            true,
            "An toàn · Nhật ký",
            vec![npm.join("_logs")],
            Kind::Files,
            "",
        )
    }
    if cargo.join("registry/index").is_dir() {
        add(
            "Cargo",
            2,
            false,
            tool,
            ["registry/cache", "registry/src", "git/checkouts"]
                .map(|x| cargo.join(x))
                .into(),
            Kind::Files,
            "",
        )
    }
    for (name, p, markers) in [
        (
            "pnpm",
            env_dir("npm_config_store_dir")
                .or_else(|| setting(&h.join(".npmrc"), "store-dir"))
                .unwrap_or(pn.join("store")),
            "v3/files v10/files v11/files",
        ),
        (
            "Yarn",
            env_dir("YARN_CACHE_FOLDER").unwrap_or(l.join("Yarn/Cache")),
            "v6 v4 .yarn-metadata.json",
        ),
        (
            "Bun",
            env_dir("BUN_INSTALL_CACHE_DIR").unwrap_or(
                env_dir("BUN_INSTALL")
                    .unwrap_or(h.join(".bun"))
                    .join("install/cache"),
            ),
            "@types* .bun-tag-* ",
        ),
        ("pip", pip, "http-v2 wheels selfcheck"),
        (
            "uv",
            env_dir("UV_CACHE_DIR").unwrap_or(l.join("uv/cache")),
            "archive-v* wheels-v*",
        ),
        (
            "Go build",
            env_dir("GOCACHE").unwrap_or(l.join("go-build")),
            "trim.txt",
        ),
        (
            "NuGet",
            env_dir("NUGET_PACKAGES").unwrap_or(h.join(".nuget/packages")),
            "microsoft.* system.*",
        ),
        (
            "Gradle",
            env_dir("GRADLE_USER_HOME")
                .unwrap_or(h.join(".gradle"))
                .join("caches"),
            "modules-2 jars-*",
        ),
        (
            "Playwright",
            env_dir("PLAYWRIGHT_BROWSERS_PATH").unwrap_or(l.join("ms-playwright")),
            "chromium-* firefox-* webkit-*",
        ),
        (
            "Puppeteer",
            env_dir("PUPPETEER_CACHE_DIR").unwrap_or(h.join(".cache/puppeteer")),
            "chrome chrome-headless-shell firefox",
        ),
    ] {
        if !p.is_absolute()
            || p.parent().is_none()
            || p == h
            || p.to_string_lossy().starts_with(r"\\")
        {
            continue;
        }
        let Some(real) = fs::canonicalize(&p).ok() else {
            continue;
        };
        let leaf = real
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let tool_name = name
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase();
        if !(leaf.contains(&tool_name)
            || leaf.contains("cache")
            || matches!(
                (name, leaf.as_str()),
                ("pnpm", "store") | ("NuGet", "packages") | ("Gradle", "caches")
            ))
        {
            continue;
        }
        if real.join(".git").exists()
            || real.join("package.json").exists()
            || real.join("Cargo.toml").exists()
        {
            continue;
        }
        if markers.split_whitespace().any(|m| {
            if let Some(prefix) = m.strip_suffix('*') {
                children(&real).any(|x| {
                    x.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .starts_with(prefix)
                })
            } else {
                real.join(m).exists()
            }
        }) {
            add(name, 2, false, tool, vec![real], Kind::Files, "")
        }
    }
    let cache = "An toàn · App tạo lại";
    // Chỉ các thư mục cache của nhân Chromium. Cookie, phiên đăng nhập và Local Storage nằm cạnh đó, không đụng.
    // App đang chạy thì chừa CacheStorage: chỉ mục của nó còn trong bộ nhớ, xoá một nửa là trang web hỏng.
    let chromium = |p: PathBuf, exe: &str| {
        let mut v: Vec<_> = [
            "Cache",
            "Code Cache",
            "GPUCache",
            "DawnCache",
            "GrShaderCache",
            "ShaderCache",
        ]
        .map(|x| p.join(x))
        .into();
        if !running(exe) {
            v.push(p.join("Service Worker/CacheStorage"))
        }
        v
    };
    for (name, dir, exe) in [
        ("VS Code", "Code", "Code.exe"),
        ("Cursor", "Cursor", "Cursor.exe"),
        ("Windsurf", "Windsurf", "Windsurf.exe"),
        ("VSCodium", "VSCodium", "VSCodium.exe"),
    ] {
        add(
            name,
            2,
            true,
            cache,
            [
                "Cache",
                "CachedData",
                "CachedExtensionVSIXs",
                "Code Cache",
                "GPUCache",
                "logs",
            ]
            .map(|x| a.join(dir).join(x))
            .into(),
            Kind::Files,
            exe,
        )
    }
    let mut versions = std::collections::BTreeMap::<String, Vec<(Vec<u32>, PathBuf)>>::new();
    for p in children(&l.join("JetBrains")) {
        let n = p.file_name().unwrap_or_default().to_string_lossy();
        if let Some(i) = n.find(|c: char| c.is_ascii_digit())
            && let Ok(v) = n[i..]
                .split('.')
                .map(str::parse)
                .collect::<Result<Vec<u32>, _>>()
        {
            versions.entry(n[..i].into()).or_default().push((v, p))
        }
    }
    for (brand, mut v) in versions {
        v.sort();
        v.pop();
        add(
            &format!("JetBrains {brand}"),
            2,
            true,
            "An toàn · Bản cũ",
            v.into_iter()
                .flat_map(|(_, p)| [p.join("caches"), p.join("log")])
                .collect(),
            Kind::Files,
            "",
        )
    }
    if running("dockerd.exe") || running("com.docker.backend.exe") {
        add(
            "Docker",
            2,
            false,
            "Tải lại · Build cache",
            vec![],
            Kind::Docker,
            "",
        )
    }
    for (name, dir, exe) in [
        ("Edge", "Microsoft/Edge/User Data", "msedge.exe"),
        ("Chrome", "Google/Chrome/User Data", "chrome.exe"),
        (
            "Brave",
            "BraveSoftware/Brave-Browser/User Data",
            "brave.exe",
        ),
        ("Vivaldi", "Vivaldi/User Data", "vivaldi.exe"),
        ("Opera", "Opera Software/Opera Stable", "opera.exe"),
        ("Cốc Cốc", "CocCoc/Browser/User Data", "browser.exe"),
        (
            "Arc",
            "Packages/TheBrowserCompany.Arc_ttt1ap7aakyb4/LocalCache/Local/Arc/User Data",
            "Arc.exe",
        ),
        ("Discord", "discord", "discord.exe"),
        ("Slack", "Slack", "slack.exe"),
        ("Teams", "Microsoft/Teams", "ms-teams.exe"),
    ] {
        let base = if ["Discord", "Slack", "Teams"].contains(&name) {
            a.join(dir)
        } else {
            l.join(dir)
        };
        let mut profiles = vec![base.clone()];
        if name == "Opera" {
            profiles.push(a.join(dir));
        }
        if name == "Teams" {
            profiles.push(l.join(
                "Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView/Default",
            ))
        }
        profiles.extend(children(&base).filter(|p| {
            p.join("Preferences").is_file()
                || p.file_name()
                    .is_some_and(|x| x == "Default" || x.to_string_lossy().starts_with("Profile "))
        }));
        add(
            name,
            3,
            true,
            cache,
            profiles
                .into_iter()
                .flat_map(|p| chromium(p, exe))
                .collect(),
            Kind::Files,
            exe,
        )
    }
    for (n, d, exe) in [
        ("Firefox", "Mozilla/Firefox/Profiles", "firefox.exe"),
        ("Zen", "zen/Profiles", "zen.exe"),
    ] {
        add(
            n,
            3,
            true,
            cache,
            children(&l.join(d))
                .flat_map(|p| [p.join("cache2"), p.join("startupCache")])
                .collect(),
            Kind::Files,
            exe,
        )
    }
    add(
        "Spotify",
        3,
        true,
        cache,
        // `Storage` là chỗ nhạc đã tải về nghe ngoại tuyến, không phải cache.
        [l.join("Spotify/Data")]
            .into_iter()
            .chain(chromium(l.join("Spotify/Browser"), "Spotify.exe"))
            .collect(),
        Kind::Files,
        "Spotify.exe",
    );
    add(
        "Epic",
        3,
        true,
        cache,
        children(&l.join("EpicGamesLauncher/Saved"))
            .filter(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with("webcache")
            })
            .flat_map(|p| chromium(p, "EpicGamesLauncher.exe"))
            .collect(),
        Kind::Files,
        "EpicGamesLauncher.exe",
    );
    add(
        "Steam",
        3,
        true,
        cache,
        [l.join("Steam/htmlcache"), l.join("Steam/htmlcache/Default")]
            .into_iter()
            .flat_map(|p| chromium(p, "steam.exe"))
            .collect(),
        Kind::Files,
        "steam.exe",
    );
    for repo in repos {
        if stopped(c) {
            break;
        }
        let p = PathBuf::from(repo);
        let paths = [
            "target",
            "node_modules",
            ".next",
            ".nuxt",
            ".svelte-kit",
            ".turbo",
            ".parcel-cache",
            ".gradle",
            "__pycache__",
            ".pytest_cache",
            ".mypy_cache",
            ".venv",
        ]
        .into_iter()
        .filter(|n| p.join(n).is_dir() && project_ok(&p, n, cfg.ngay_du_an, current, c))
        .map(|n| p.join(n))
        .collect();
        add(
            &p.file_name().unwrap_or_default().to_string_lossy(),
            4,
            false,
            "Tải lại · Thư mục build",
            paths,
            Kind::Project(p.clone(), cfg.ngay_du_an),
            "",
        )
    }
    jobs
}
