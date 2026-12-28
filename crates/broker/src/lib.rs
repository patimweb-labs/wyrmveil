//! Brings two devices together. Keeps everything in memory only and never
//! writes codes, addresses or descriptions of connections anywhere.
use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Router, routing::get};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{sleep_until, timeout};
use wyrmveil_session::{CODE_LIFE, Code, Ice, LARGEST, Role, ToBroker, ToClient};

const MINUTE: Duration = Duration::from_secs(60);
const WRONG_PER_SOURCE: usize = 5;
const WRONG_IN_ALL: usize = 100;
const CONNECTIONS: usize = 500;
const PER_SOURCE: usize = 10;
/// Enough for one offer or answer and all candidates.
const MESSAGES: usize = 100;
const UNKNOWN: &str = "Code ungültig oder abgelaufen";

#[derive(Clone)]
pub struct Settings {
    pub code_life: Duration,
    /// After both met, they need the broker only until the connection stands.
    pub meeting: Duration,
    /// The proxy in front says where a connection comes from.
    pub proxy: bool,
    pub turn_urls: Vec<String>,
    pub turn_secret: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            code_life: CODE_LIFE,
            meeting: MINUTE,
            proxy: false,
            turn_urls: vec![],
            turn_secret: String::new(),
        }
    }
}
/// The other end of a session.
struct Partner {
    send: mpsc::Sender<ToClient>,
}
struct Waiting {
    until: Instant,
    send: mpsc::Sender<ToClient>,
    met: oneshot::Sender<Partner>,
}
#[derive(Default)]
struct Shared {
    waiting: HashMap<Code, Waiting>,
    wrong: HashMap<IpAddr, VecDeque<Instant>>,
    wrong_in_all: VecDeque<Instant>,
    open: HashMap<IpAddr, usize>,
}
pub struct Broker {
    settings: Settings,
    shared: Mutex<Shared>,
}
fn recent(times: &mut VecDeque<Instant>, now: Instant) -> usize {
    while times
        .front()
        .is_some_and(|t| now.saturating_duration_since(*t) >= MINUTE)
    {
        times.pop_front();
    }
    times.len()
}
/// Neighbours in one IPv6 network usually are one and the same device.
fn source(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(a) => {
            let s = a.segments();
            IpAddr::V6([s[0], s[1], s[2], s[3], 0, 0, 0, 0].into())
        }
        v4 => v4,
    }
}
pub fn router(settings: Settings) -> Router {
    let broker = Arc::new(Broker {
        settings,
        shared: Default::default(),
    });
    Router::new()
        .route("/v1/session", get(open))
        .route("/gesund", get(|| async { "ok" }))
        .with_state(broker)
}
async fn open(
    State(b): State<Arc<Broker>>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    up: WebSocketUpgrade,
) -> Response {
    let mut ip = from.ip();
    if b.settings.proxy {
        // The last entry is the one our own proxy has added.
        let said = headers
            .get_all("x-forwarded-for")
            .iter()
            .next_back()
            .and_then(|v| v.to_str().ok()?.rsplit(',').next()?.trim().parse().ok());
        let Some(said) = said else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        ip = said
    }
    // Browsers are no clients of ours, and foreign pages should not use us.
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ip = source(ip);
    let Some(place) = Place::take(&b, ip) else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    up.max_message_size(LARGEST)
        .max_frame_size(LARGEST)
        .on_upgrade(move |socket| async move {
            let _place = place;
            serve(&b, ip, socket).await
        })
}
/// Counts open connections, whatever way they end.
struct Place(Arc<Broker>, IpAddr);
impl Place {
    fn take(b: &Arc<Broker>, ip: IpAddr) -> Option<Self> {
        let mut s = b.shared.lock().unwrap();
        if s.open.values().sum::<usize>() >= CONNECTIONS {
            return None;
        }
        let n = s.open.entry(ip).or_default();
        if *n >= PER_SOURCE {
            return None;
        }
        *n += 1;
        Some(Self(b.clone(), ip))
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let mut s = self.0.shared.lock().unwrap();
        if let Some(n) = s.open.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                s.open.remove(&self.1);
            }
        }
    }
}
async fn say(socket: &mut WebSocket, m: &ToClient) -> bool {
    let Ok(text) = serde_json::to_string(m) else {
        return false;
    };
    let send = socket.send(Message::Text(text.into()));
    matches!(timeout(Duration::from_secs(5), send).await, Ok(Ok(())))
}
async fn close(socket: &mut WebSocket, reason: &str) {
    let reason = reason.into();
    say(socket, &ToClient::Closed { reason }).await;
    let _ = timeout(Duration::from_secs(2), socket.send(Message::Close(None))).await;
    // Windows throws the last message away if we hang up while something of the
    // other side is still unread. So it hangs up first, but gets no long wait.
    let read = async { while let Some(Ok(_)) = socket.recv().await {} };
    let _ = timeout(Duration::from_secs(2), read).await;
}
/// None when the connection is gone or something else than our messages comes.
async fn hear(socket: &mut WebSocket) -> Option<ToBroker> {
    loop {
        match socket.recv().await?.ok()? {
            Message::Text(t) => return serde_json::from_str(&t).ok(),
            Message::Ping(_) | Message::Pong(_) => (),
            _ => return None,
        }
    }
}
async fn serve(b: &Broker, ip: IpAddr, mut socket: WebSocket) {
    match timeout(Duration::from_secs(10), hear(&mut socket)).await {
        Ok(Some(ToBroker::Create {})) => host(b, socket).await,
        Ok(Some(ToBroker::Claim { code })) => helper(b, ip, &code, socket).await,
        _ => close(&mut socket, "Unerwartete Nachricht").await,
    }
}
/// Takes the code back when the host leaves.
struct Offered<'a>(&'a Broker, Code);
impl Drop for Offered<'_> {
    fn drop(&mut self) {
        self.0.shared.lock().unwrap().waiting.remove(&self.1);
    }
}
async fn host(b: &Broker, mut socket: WebSocket) {
    let until = Instant::now() + b.settings.code_life;
    let (send, mut receive) = mpsc::channel(32);
    let (met, mut partner) = oneshot::channel();
    let Ok(code) = b.new_code(Waiting { until, send, met }) else {
        return close(&mut socket, "Gerade nicht möglich").await;
    };
    let offered = Offered(b, code.clone());
    let seconds = b.settings.code_life.as_secs();
    if !say(&mut socket, &ToClient::Code { code, seconds }).await {
        return;
    }
    let partner = tokio::select! {
        p = &mut partner => p.ok(),
        _ = sleep_until(until.into()) => return close(&mut socket, "Code abgelaufen").await,
        // Nothing is to be said before somebody came.
        _ = hear(&mut socket) => return,
    };
    drop(offered);
    if let Some(partner) = partner {
        together(b, Role::Host, socket, partner, &mut receive).await
    }
}
async fn helper(b: &Broker, ip: IpAddr, code: &Code, mut socket: WebSocket) {
    let (send, mut receive) = mpsc::channel(32);
    let partner = match b.claim(ip, code, send, Instant::now()) {
        Ok(p) => p,
        Err(why) => return close(&mut socket, why).await,
    };
    together(b, Role::Helper, socket, partner, &mut receive).await
}
async fn together(
    b: &Broker,
    role: Role,
    mut socket: WebSocket,
    partner: Partner,
    receive: &mut mpsc::Receiver<ToClient>,
) {
    let ice = b.ice();
    if !say(&mut socket, &ToClient::Matched { ice }).await {
        return;
    }
    let end = Instant::now() + b.settings.meeting;
    let (mut count, mut described) = (0, false);
    loop {
        tokio::select! {
            m = hear(&mut socket) => {
                count += 1;
                let m = match (role, m) {
                    _ if count > MESSAGES => None,
                    (Role::Host, Some(ToBroker::Offer { sdp })) if !described => {
                        described = true;
                        Some(ToClient::Offer { sdp })
                    }
                    (Role::Helper, Some(ToBroker::Answer { sdp })) if !described => {
                        described = true;
                        Some(ToClient::Answer { sdp })
                    }
                    (_, Some(ToBroker::Candidate { candidate })) => {
                        Some(ToClient::Candidate { candidate })
                    }
                    _ => None,
                };
                // With our sender the other side ends as well.
                let Some(m) = m else { return close(&mut socket, "Beendet").await };
                if partner.send.try_send(m).is_err() {
                    return close(&mut socket, "Gegenstelle ist weg").await;
                }
            }
            m = receive.recv() => match m {
                Some(m) => if !say(&mut socket, &m).await { return },
                None => return close(&mut socket, "Gegenstelle ist weg").await,
            },
            _ = sleep_until(end.into()) => return close(&mut socket, "Zeit abgelaufen").await,
        }
    }
}
impl Broker {
    fn new_code(&self, w: Waiting) -> Result<Code> {
        let mut s = self.shared.lock().unwrap();
        loop {
            let n = getrandom::u64().map_err(|e| anyhow::anyhow!("{e}"))?;
            let Some(code) = Code::from_random(n) else {
                continue;
            };
            if !s.waiting.contains_key(&code) {
                s.waiting.insert(code.clone(), w);
                return Ok(code);
            }
        }
    }
    /// Looks and removes in one step: a second one comes too late.
    fn claim(
        &self,
        ip: IpAddr,
        code: &Code,
        send: mpsc::Sender<ToClient>,
        now: Instant,
    ) -> Result<Partner, &'static str> {
        let mut s = self.shared.lock().unwrap();
        s.wrong.retain(|_, t| recent(t, now) > 0);
        let mine = s.wrong.get(&ip).map_or(0, VecDeque::len);
        if mine >= WRONG_PER_SOURCE || recent(&mut s.wrong_in_all, now) >= WRONG_IN_ALL {
            return Err("Zu viele Versuche, bitte eine Minute warten");
        }
        if let Some(w) = s.waiting.remove(code)
            && now < w.until
            && w.met.send(Partner { send }).is_ok()
        {
            return Ok(Partner { send: w.send });
        }
        s.wrong.entry(ip).or_default().push_back(now);
        s.wrong_in_all.push_back(now);
        Err(UNKNOWN)
    }
    /// The way coturn understands with use-auth-secret.
    fn ice(&self) -> Ice {
        if self.settings.turn_urls.is_empty() {
            return Ice::default();
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let until = now.as_secs() + 4 * 3600;
        let user = format!("{until}:{:08x}", getrandom::u32().unwrap_or(0));
        let mut mac = Hmac::<sha1::Sha1>::new_from_slice(self.settings.turn_secret.as_bytes())
            .expect("any length");
        mac.update(user.as_bytes());
        Ice {
            urls: self.settings.turn_urls.clone(),
            password: STANDARD.encode(mac.finalize().into_bytes()),
            user,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn broker() -> Broker {
        Broker {
            settings: Settings::default(),
            shared: Default::default(),
        }
    }
    fn offer(b: &Broker, until: Instant) -> (Code, oneshot::Receiver<Partner>) {
        let (met, partner) = oneshot::channel();
        let send = mpsc::channel(1).0;
        (b.new_code(Waiting { until, send, met }).unwrap(), partner)
    }
    fn ip(n: u8) -> IpAddr {
        [192, 0, 2, n].into()
    }
    #[test]
    fn a_code_works_once_and_in_time() {
        let (b, t) = (broker(), Instant::now());
        let (code, _partner) = offer(&b, t + MINUTE);
        let send = || mpsc::channel(1).0;
        assert!(b.claim(ip(1), &code, send(), t).is_ok());
        assert_eq!(b.claim(ip(1), &code, send(), t).err(), Some(UNKNOWN));
        let (late, _partner) = offer(&b, t + MINUTE);
        assert_eq!(
            b.claim(ip(1), &late, send(), t + MINUTE).err(),
            Some(UNKNOWN)
        );
        let (left, partner) = offer(&b, t + MINUTE);
        drop(partner);
        assert_eq!(b.claim(ip(1), &left, send(), t).err(), Some(UNKNOWN));
    }
    #[test]
    fn many_at_once_and_only_one_wins() {
        let (b, t) = (broker(), Instant::now());
        let (code, _partner) = offer(&b, t + MINUTE);
        let wins = std::thread::scope(|s| {
            let all: Vec<_> = (0..32)
                .map(|n| {
                    let (b, code) = (&b, &code);
                    s.spawn(move || b.claim(ip(n), code, mpsc::channel(1).0, t).is_ok())
                })
                .collect();
            all.into_iter().map(|h| h.join().unwrap() as u8).sum::<u8>()
        });
        assert_eq!(wins, 1);
    }
    #[test]
    fn guessing_is_slowed_down() {
        let (b, t) = (broker(), Instant::now());
        let (code, _partner) = offer(&b, t + MINUTE * 3);
        let wrong = Code::from_random(1).unwrap();
        let send = || mpsc::channel(1).0;
        for _ in 0..WRONG_PER_SOURCE {
            assert_eq!(b.claim(ip(1), &wrong, send(), t).err(), Some(UNKNOWN));
        }
        // Now even the right one does not help, and it is not used up by that.
        assert!(b.claim(ip(1), &code, send(), t).err().unwrap() != UNKNOWN);
        for n in 0..(WRONG_IN_ALL - WRONG_PER_SOURCE) {
            let _ = b.claim(ip(2 + (n / 5) as u8), &wrong, send(), t);
        }
        assert!(b.claim(ip(200), &code, send(), t).err().unwrap() != UNKNOWN);
        assert!(b.claim(ip(1), &code, send(), t + MINUTE).is_ok());
    }
    #[test]
    fn sources_are_grouped() {
        let a = |s: &str| source(s.parse().unwrap());
        assert_eq!(a("2001:db8:1:2::1"), a("2001:db8:1:2:3:4:5:6"));
        assert_ne!(a("2001:db8:1:2::1"), a("2001:db8:1:3::1"));
        assert_eq!(a("::ffff:192.0.2.1"), ip(1));
    }
}
