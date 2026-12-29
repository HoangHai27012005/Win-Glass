use crate::{t, tf};

pub const LATEST: &str = "https://api.github.com/repos/HoangHai27012005/Win-Glass/releases/latest";
const DOWNLOADS: &str = "https://github.com/HoangHai27012005/Win-Glass/releases/download/";
const ASSET: &str = "Pilune-Setup.exe";
const MAX_SIZE: u64 = 200 << 20;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    #[default]
    Idle,
    NotInstalled,
    Checking,
    Latest,
    NoRelease,
    Getting { version: String, percent: u8 },
    Ready(String),
    Failed(String),
}

impl Update {
    pub fn text(&self) -> String {
        match self {
            Self::Idle => t!("Tải ở nền, cài khi mở Win Glass lần sau", "Downloads in the background, installs next time Win Glass opens").into(),
            Self::NotInstalled => t!("Bản này chạy trực tiếp. Hãy cài bằng Win-Glass-Setup.exe để tự cập nhật", "This copy is not installed. Use Win-Glass-Setup.exe to get updates").into(),
            Self::Checking => t!("Đang tìm bản mới…", "Checking for updates…").into(),
            Self::Latest => t!("Bạn đang dùng bản mới nhất", "You have the latest version").into(),
            Self::NoRelease => t!("Chưa có bản phát hành nào", "No release has been published yet").into(),
            Self::Getting { version, percent } => tf!("Đang tải bản {version}, {percent}%", "Downloading version {version}, {percent}%"),
            Self::Ready(version) => tf!("Bản {version} đã tải xong", "Version {version} is ready to install"),
            Self::Failed(why) => tf!("Chưa cập nhật được: {why}", "Update failed: {why}"),
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Getting { .. })
    }
}

pub fn ready_notice(version: &str) -> String {
    tf!("Có Win Glass {version}, bấm để cập nhật", "Win Glass {version} is ready. Click to update")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut next = || parts.next().filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?.parse().ok();
    let out = [next()?, next()?, next()?];
    parts.next().is_none().then_some(out)
}

pub fn newer(version: &str, than: &str) -> bool {
    matches!((numbers(version), numbers(than)), (Some(a), Some(b)) if a > b)
}

pub fn parse(json: &[u8]) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let version = numbers(v["tag_name"].as_str()?)?.map(|n| n.to_string()).join(".");
    let asset = v["assets"].as_array()?.iter().find(|a| a["name"] == ASSET)?;
    let url = asset["browser_download_url"].as_str().filter(|u| u.starts_with(DOWNLOADS))?;
    let size = asset["size"].as_u64().filter(|n| (1..=MAX_SIZE).contains(n))?;
    let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_ascii_lowercase();
    (sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| Release { version, url: url.into(), size, sha256 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        for not in ["0.1.0", "0.0.9", "0.2.0-beta", "0.2", "0.2.0.1", "", "+1.0.0"] {
            assert!(!newer(not, "0.1.0"), "{not}");
        }
    }

    #[test]
    fn only_a_checked_installer_from_this_repo_is_accepted() {
        let sha = "ab".repeat(32);
        let reply = |tag: &str, name: &str, url: &str, size: u64, digest: &str| {
            serde_json::json!({ "tag_name": tag, "assets": [
                { "name": "source.zip" },
                { "name": name, "browser_download_url": url, "size": size, "digest": digest },
            ]})
            .to_string()
        };
        let good = format!("{DOWNLOADS}v0.2.0/{ASSET}");
        let digest = format!("sha256:{sha}");
        assert_eq!(
            parse(reply("v0.2.0", ASSET, &good, 9, &digest).as_bytes()),
            Some(Release { version: "0.2.0".into(), url: good.clone(), size: 9, sha256: sha })
        );
        for bad in [
            reply("v0.2.0", ASSET, "https://example.com/Pilune-Setup.exe", 9, &digest),
            reply("v0.2.0", "other.exe", &good, 9, &digest),
            reply("v0.2.0", ASSET, &good, 0, &digest),
            reply("v0.2.0", ASSET, &good, MAX_SIZE + 1, &digest),
            reply("v0.2.0", ASSET, &good, 9, "sha256:12"),
            reply("new-version", ASSET, &good, 9, &digest),
            "{}".into(),
            "không phải json".into(),
        ] {
            assert_eq!(parse(bad.as_bytes()), None, "{bad}");
        }
    }
}
