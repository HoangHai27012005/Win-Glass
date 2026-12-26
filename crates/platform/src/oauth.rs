//! Đăng nhập trên trình duyệt hệ thống. Không chuyển lỗi mạng hay phản hồi thô lên giao diện.
use pilune_core::t;
use crate::{
    google::{base64url_encode, sha256},
    http::{self, Redirects, percent_encode},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

type Result<T> = std::result::Result<T, &'static str>;
fn bad() -> &'static str { t!("Máy chủ đăng nhập trả lời không hợp lệ", "Invalid sign-in response") }
pub(crate) fn needs_login(msg: &str) -> bool {
    matches!(msg, "Phiên đã hết hạn, bạn hãy đăng nhập lại" | "Session expired. Sign in again")
}

fn again() -> &'static str { t!("Phiên đã hết hạn, bạn hãy đăng nhập lại", "Session expired. Sign in again") }
fn login_cancelled() -> &'static str { t!("Đã huỷ đăng nhập", "Sign-in cancelled") }
static LOCK: Mutex<()> = Mutex::new(());
type SendRequest<'a> = dyn Fn(&str, Option<(&str, &str)>) -> Result<Value> + Sync + 'a;
pub fn request(url: &str, body: Option<(&str, &str)>) -> Result<Value> {
    let headers = body.map(|(ty, _)| [("Content-Type", ty)]);
    let r = http::send(
        if body.is_some() { "POST" } else { "GET" },
        url,
        headers.as_ref().map_or(&[], |h| h.as_slice()),
        body.map(|(_, b)| b.as_bytes()),
        65536,
        Duration::from_secs(15),
        Redirects::Never,
    )
    .map_err(|_| t!("Không kết nối được máy chủ đăng nhập", "Could not reach sign-in server"))?;
    if (200..300).contains(&r.status) && r.body.is_empty() {
        return Ok(Value::Null);
    }
    let v: Value = serde_json::from_slice(&r.body).map_err(|_| bad())?;
    match r.status {
        200..=299 => Ok(v),
        400 if v["error"] == "invalid_grant" => Ok(json!({"error":"invalid_grant"})),
        _ => Err(bad()),
    }
}
fn random() -> Result<String> {
    let mut bytes = [0; 32];
    // SAFETY: Windows ghi đúng độ dài vùng đệm, dùng bộ sinh số của hệ thống.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(|_| t!("Không tạo được số ngẫu nhiên", "Random number failed"))?;
    Ok(base64url_encode(&bytes))
}
fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(k, v)| format!("{k}={}", percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}
fn decode(s: &str) -> Option<String> {
    let mut bytes = s.bytes();
    let mut out = Vec::new();
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'%' => {
                ((bytes.next()? as char).to_digit(16)? * 16
                    + (bytes.next()? as char).to_digit(16)?) as u8
            }
            b'+' => b' ',
            _ => b,
        });
    }
    String::from_utf8(out).ok()
}
fn params(q: &str) -> Option<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for pair in q.split('&') {
        let (k, v) = pair.split_once('=')?;
        if map.insert(decode(k)?, decode(v)?).is_some() {
            return None;
        }
    }
    Some(map)
}
fn callback(raw: &str, host: &str, state: &str, issuer: &str) -> Option<Result<String>> {
    let mut lines = raw.split("\r\n");
    let query = lines
        .next()?
        .strip_prefix("GET /xong?")?
        .strip_suffix(" HTTP/1.1")?;
    let mut hosts = lines
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case("host"));
    if hosts.next()?.1.trim() != host || hosts.next().is_some() {
        return None;
    }
    let mut q = params(query)?;
    if q.get("state")? != state || q.get("iss").is_some_and(|v| v != issuer) {
        return None;
    }
    if q.contains_key("error") {
        return Some(Err(t!("Bạn đã từ chối đăng nhập", "Sign-in denied")));
    }
    Some(Ok(q.remove("code").filter(|s| !s.is_empty())?))
}
fn read_request(s: &mut TcpStream, end: Instant) -> Option<String> {
    let mut buf = [0; 16384];
    let mut n = 0;
    while n < buf.len() {
        s.set_read_timeout(Some(end.checked_duration_since(Instant::now())?))
            .ok()?;
        let count = s.read(&mut buf[n..]).ok()?;
        if count == 0 {
            return None;
        }
        n += count;
        if buf[..n].ends_with(b"\r\n\r\n") {
            return String::from_utf8(buf[..n].to_vec()).ok();
        }
    }
    None
}
fn wait(
    listener: TcpListener,
    state: &str,
    issuer: &str,
    cancel: &AtomicBool,
    end: Instant,
) -> Result<(String, TcpStream)> {
    let host = listener.local_addr().map_err(|_| bad())?.to_string();
    listener.set_nonblocking(true).map_err(|_| bad())?;
    while Instant::now() < end {
        if cancel.load(Ordering::Acquire) {
            return Err(login_cancelled());
        }
        let mut s = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }
            Err(_) => return Err(bad()),
        };
        s.set_nonblocking(false).map_err(|_| bad())?;
        s.set_write_timeout(Some(Duration::from_secs(1)))
            .map_err(|_| bad())?;
        match read_request(&mut s, end.min(Instant::now() + Duration::from_secs(2)))
            .and_then(|r| callback(&r, &host, state, issuer))
        {
            Some(Ok(code)) => return Ok((code, s)),
            Some(Err(e)) => {
                page(&mut s, e);
                return Err(e);
            }
            None => {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
            }
        }
    }
    Err(t!("Đã hết 5 phút chờ đăng nhập", "Sign-in timed out after 5 min"))
}
fn page(s: &mut TcpStream, msg: &str) {
    let _ = write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{msg}"
    );
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty() && !s.contains(char::is_control))
        .ok_or(bad())
}
#[derive(Deserialize)]
struct Server {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: Option<String>,
    revocation_endpoint: Option<String>,
}
fn https(url: &str) -> bool {
    url.starts_with("https://")
        && !url.contains(['#', '\\', '{', '}', '"'])
        && http::parse_url(url).is_ok()
}
fn metadata(v: &Value, issuer: &str) -> Result<Server> {
    let m: Server = serde_json::from_value(v.clone()).map_err(|_| bad())?;
    if m.issuer != issuer
        || ![
            Some(&m.authorization_endpoint),
            Some(&m.token_endpoint),
            m.registration_endpoint.as_ref(),
            m.revocation_endpoint.as_ref(),
        ]
        .into_iter()
        .flatten()
        .all(|s| https(s))
    {
        return Err(bad());
    }
    Ok(m)
}
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    binding: String,
    session: String,
    id: String,
    secret: String,
    port: u16,
    access: String,
    refresh: String,
    until: u64,
}
pub struct Flow<'a> {
    key: &'a str,
    issuer: &'a str,
    scopes: &'a [String],
    resource: &'a str,
    binding: String,
    desktop: Option<&'a str>,
    send: &'a SendRequest<'a>,
    #[cfg(test)]
    memory: Mutex<String>,
}
impl<'a> Flow<'a> {
    pub fn new(
        key: &'a str,
        issuer: &'a str,
        scopes: &'a [String],
        resource: &'a str,
        owner: &str,
        desktop: Option<&'a str>,
        send: &'a SendRequest<'a>,
    ) -> Self {
        let binding = json!([issuer, scopes, resource, owner, desktop]).to_string();
        Self {
            key,
            issuer,
            scopes,
            resource,
            binding,
            desktop,
            send,
            #[cfg(test)]
            memory: Mutex::default(),
        }
    }
    fn discover(&self) -> Result<Server> {
        if !https(self.issuer)
            || self.issuer.contains('?')
            || (!self.resource.is_empty() && !https(self.resource))
        {
            return Err(bad());
        }
        let rest = self.issuer.strip_prefix("https://").ok_or(bad())?;
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let url = if self.desktop.is_some() {
            format!("{}/.well-known/openid-configuration", self.issuer)
        } else {
            format!("https://{host}/.well-known/oauth-authorization-server{path}")
        };
        metadata(&(self.send)(&url, None)?, self.issuer)
    }
    fn load(&self) -> Option<Saved> {
        #[cfg(not(test))]
        let raw = crate::secrets::get("dang-nhap", self.key)?;
        #[cfg(test)]
        let raw = {
            let _ = self.key;
            self.memory.lock().ok()?.clone()
        };
        let s: Saved = serde_json::from_str(&raw).ok()?;
        (s.binding == self.binding).then_some(s)
    }
    fn save(&self, s: &Saved) -> Result<()> {
        let raw = serde_json::to_string(s).map_err(|_| bad())?;
        self.write(&raw)
    }
    fn write(&self, raw: &str) -> Result<()> {
        #[cfg(not(test))]
        {
            crate::secrets::set("dang-nhap", self.key, raw)
                .map_err(|_| t!("Không cập nhật được thông tin đăng nhập trên Windows", "Could not update Windows credentials"))
        }
        #[cfg(test)]
        {
            *self.memory.lock().unwrap() = raw.into();
            Ok(())
        }
    }
    pub fn session(&self) -> Option<String> {
        self.load()
            .filter(|s| !s.access.is_empty())
            .map(|s| s.session)
    }
    pub fn connected(&self) -> bool {
        self.session().is_some()
    }
    fn post(&self, s: &Saved, url: &str, args: Vec<(&str, &str)>) -> Result<Value> {
        let mut fields = vec![("client_id", s.id.as_str())];
        if !s.secret.is_empty() {
            fields.push(("client_secret", &s.secret))
        }
        fields.extend(args);
        (self.send)(
            url,
            Some(("application/x-www-form-urlencoded", &form(&fields))),
        )
    }

    fn store_token(&self, s: &mut Saved, v: Value) -> Result<String> {
        if v["error"] == "invalid_grant" {
            s.access.clear();
            s.refresh.clear();
            self.save(s)?;
            return Err(again());
        }
        s.access = field(&v, "access_token")?.into();
        if v.get("refresh_token").is_some() {
            s.refresh = field(&v, "refresh_token")?.into()
        }
        s.until = match v.get("expires_in") {
            Some(n) => now().saturating_add(n.as_u64().ok_or(bad())?),
            None => u64::MAX,
        };
        self.save(s)?;
        Ok(s.access.clone())
    }
    pub fn access(&self) -> Result<String> {
        let _guard = LOCK.lock().map_err(|_| bad())?;
        let mut s = self.load().ok_or(again())?;
        if s.access.is_empty() {
            return Err(again());
        }
        if s.until > now() + 60 {
            return Ok(s.access);
        }
        if s.refresh.is_empty() {
            s.access.clear();
            self.save(&s)?;
            return Err(again());
        }
        let m = self.discover()?;
        let mut args = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", &s.refresh),
        ];
        if !self.resource.is_empty() {
            args.push(("resource", self.resource))
        }
        let v = self.post(&s, &m.token_endpoint, args)?;
        self.store_token(&mut s, v)
    }
    pub fn logout(&self) -> Result<()> {
        let _guard = LOCK.lock().map_err(|_| bad())?;
        if let Some(s) = self.load() {
            let revoked = self.discover().and_then(|m| {
                if let Some(url) = m.revocation_endpoint {
                    self.post(
                        &s,
                        &url,
                        vec![(
                            "token",
                            if s.refresh.is_empty() {
                                &s.access
                            } else {
                                &s.refresh
                            },
                        )],
                    )?;
                }
                Ok(())
            });
            self.write("")?;
            revoked.map_err(|_| t!("Đã xoá trên máy, hãy kiểm tra quyền trên dịch vụ", "Removed locally. Check service permissions"))?;
        }
        Ok(())
    }
    pub fn login(&self, cancel: &AtomicBool, open: impl FnOnce(&str) -> Result<()>) -> Result<()> {
        let m = self.discover()?;
        let mut s = self.load().unwrap_or_default();
        let listener = TcpListener::bind(("127.0.0.1", s.port))
            .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
            .map_err(|_| t!("Không mở được cổng đăng nhập", "Could not open login port"))?;
        let addr = listener.local_addr().map_err(|_| bad())?;
        let uri = format!("http://{addr}/xong");
        if let Some(id) = self.desktop {
            s.id = id.into()
        } else if s.id.is_empty() || s.port != addr.port() {
            let data = json!({"client_name":"Pilune","redirect_uris":[uri],"token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"],"response_types":["code"]});
            let v = (self.send)(
                m.registration_endpoint.as_deref().ok_or(bad())?,
                Some(("application/json", &data.to_string())),
            )?;
            s.id = field(&v, "client_id")?.into();
            s.secret = v["client_secret"].as_str().unwrap_or_default().into();
        }
        s.binding = self.binding.clone();
        s.port = addr.port();
        // Giữ đăng ký nếu trình duyệt không mở được hoặc người dùng từ chối.
        if s.access.is_empty() {
            self.save(&s)?;
        }
        let state = random()?;
        let verifier = random()?;
        let challenge = base64url_encode(&sha256(verifier.as_bytes()).ok_or(bad())?);
        let scope = self.scopes.join(" ");
        let mut fields = vec![
            ("response_type", "code"),
            ("client_id", &s.id),
            ("redirect_uri", &uri),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("scope", &scope),
        ];
        if !self.resource.is_empty() {
            fields.push(("resource", self.resource))
        }
        if self.desktop.is_some() {
            fields.push(("access_type", "offline"))
        }
        let sep = if m.authorization_endpoint.contains('?') {
            '&'
        } else {
            '?'
        };
        if cancel.load(Ordering::Acquire) {
            return Err(login_cancelled());
        }
        open(&format!(
            "{}{sep}{}",
            m.authorization_endpoint,
            form(&fields)
        ))?;
        let (code, mut socket) = wait(
            listener,
            &state,
            self.issuer,
            cancel,
            Instant::now() + Duration::from_secs(300),
        )?;
        let mut args = vec![
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &uri),
            ("code_verifier", &verifier),
        ];
        if !self.resource.is_empty() {
            args.push(("resource", self.resource))
        }
        let result = self.post(&s, &m.token_endpoint, args).and_then(|v| {
            let _guard = LOCK.lock().map_err(|_| bad())?;
            if cancel.load(Ordering::Acquire) {
                return Err(login_cancelled());
            }
            s.refresh.clear();
            // Dấu phiên riêng để không trộn lịch sử hai lần đăng nhập.
            s.session = random()?;
            self.store_token(&mut s, v).map(|_| ())
        });
        page(
            &mut socket,
            result
                .err()
                .unwrap_or(t!("Đã đăng nhập, bạn đóng trang này được rồi", "Signed in. You can close this page")),
        );
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    #[test]
    fn callback_checks_origin_state_and_denial() {
        let parse = |host: &str, q: &str| {
            callback(
                &format!("GET /xong?{q} HTTP/1.1\r\nHost: {host}\r\n\r\n"),
                "local",
                "ok",
                "https://issuer",
            )
        };
        assert!(parse("other", "state=ok&code=a").is_none());
        for q in [
            "state=no&code=a",
            "state=ok&iss=other&code=a",
            "state=ok&state=no&code=a",
        ] {
            assert!(parse("local", q).is_none());
        }
        assert!(
            parse("local", "state=ok&error=access_denied")
                .unwrap()
                .is_err()
        );
        assert_eq!(
            parse("local", "state=ok&iss=https%3A%2F%2Fissuer&code=a%2Bb")
                .unwrap()
                .unwrap(),
            "a+b"
        );
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        assert!(wait(listener, "", "", &AtomicBool::new(false), Instant::now()).is_err());
    }
    #[test]
    fn rejects_garbage_and_redirects() {
        for status in ["200 OK", "307 Temporary Redirect"] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let addr = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                read_request(&mut s, Instant::now() + Duration::from_secs(3)).unwrap();
                write!(s,"HTTP/1.1 {status}\r\nLocation: http://{addr}/more\r\nConnection: close\r\nContent-Length: 1\r\n\r\nx").unwrap();
                drop(s);
                listener.set_nonblocking(true).unwrap();
                std::thread::sleep(Duration::from_millis(200));
                assert!(listener.accept().is_err());
            });
            assert!(request(&format!("http://{addr}"), None).is_err());
            server.join().unwrap();
        }
    }
    #[test]
    fn cancelled_browser_keeps_registration_for_retry() {
        let count = AtomicUsize::new(0);
        let mock = |url: &str, _: Option<(&str, &str)>| {
            if url.ends_with("/reg") {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(json!({"client_id":"app"}))
            } else {
                Ok(
                    json!({"issuer":"https://example.org","registration_endpoint":"https://example.org/reg",
                    "authorization_endpoint":"https://example.org/auth","token_endpoint":"https://example.org/token"}),
                )
            }
        };
        let flow = Flow::new("mock", "https://example.org", &[], "", "scope", None, &mock);
        for _ in 0..2 {
            assert!(
                flow.login(&AtomicBool::new(false), |_| Err(login_cancelled()))
                    .is_err()
            );
            assert!(!flow.connected());
        }
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn login_refresh_and_logout() {
        let calls = AtomicUsize::new(0);
        let mock = |url: &str, body: Option<(&str, &str)>| {
            let data = body.map(|b| b.1).unwrap_or("");
            let v = match url {
                "https://example.org/.well-known/oauth-authorization-server" => {
                    json!({"issuer":"https://example.org","registration_endpoint":"https://example.org/reg","authorization_endpoint":"https://example.org/auth","token_endpoint":"https://example.org/token","revocation_endpoint":"https://example.org/revoke"})
                }
                "https://example.org/reg" => {
                    assert!(data.contains("Pilune"));
                    json!({"client_id":"app","client_secret":"s"})
                }
                "https://example.org/token" if data.contains("code_verifier=") => {
                    json!({"access_token":"a","refresh_token":"one","expires_in":20})
                }
                "https://example.org/token" if data.contains("refresh_token=one") => {
                    calls.fetch_add(1, Ordering::SeqCst);
                    json!({"access_token":"b","refresh_token":"two","expires_in":3600})
                }
                "https://example.org/token" => {
                    assert!(data.contains("refresh_token=two"));
                    json!({"error":"invalid_grant"})
                }
                "https://example.org/revoke" => {
                    assert!(data.contains("token=two"));
                    Value::Null
                }
                _ => panic!(),
            };
            Ok(v)
        };
        let flow = Flow::new("mock", "https://example.org", &[], "", "scope", None, &mock);
        let browser = |url: &str| {
            let q = params(url.split_once('?').unwrap().1).unwrap();
            assert_eq!(q["code_challenge"].len(), 43);
            let host = q["redirect_uri"]
                .trim_start_matches("http://")
                .trim_end_matches("/xong")
                .to_owned();
            let mut socket = TcpStream::connect(&host).unwrap();
            write!(
                socket,
                "GET /xong?state={}&code=test HTTP/1.1\r\nHost: {host}\r\n\r\n",
                q["state"]
            )
            .unwrap();
            Ok(())
        };
        flow.login(&AtomicBool::new(false), browser).unwrap();
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| assert!(flow.access().unwrap() == "b"));
            }
        });
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let mut saved = flow.load().unwrap();
        assert!(saved.refresh == "two");
        let addr = ([127, 0, 0, 1], saved.port).into();
        assert!(TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_err());
        flow.logout().unwrap();
        assert!(!flow.connected());
        saved.until = 0;
        flow.save(&saved).unwrap();
        assert!(flow.access().is_err());
        assert!(!flow.connected());
        assert!(metadata(&json!({"issuer":"http://bad"}), "https://example.org").is_err());
    }
}
