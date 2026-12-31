//! A pretend iPhone behind a pretend USB service, speaking the real protocol over TCP and TLS.
//!
//! It copies what an iPhone with iOS 27.3 was seen doing, with made-up content. The code under
//! test, including the `idevice` library, runs exactly as it does with a cable.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use griddo_core::device::DeviceId;
use griddo_device::{UsbConfig, UsbGateway};
use plist::{Date, Dictionary, Value};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{DEFAULT_VERSIONS, ServerConfig, crypto::ring, pki_types::PrivateKeyDer},
};

pub const UDID: &str = "00008140-000A1B2C3D4E5F60";
pub const ANOTHER_UDID: &str = "00008140-00060F5E4D3C2B1A";
/// Names this computer in the pairing record that it starts with.
const HOST_ON_RECORD: &str = "HOST-ON-RECORD";
/// Domain and key of what the iPhone tells about its battery and storage.
pub const BATTERY: (&str, &str) = ("com.apple.mobile.battery", "BatteryCurrentCapacity");
pub const TOTAL_SPACE: (&str, &str) = ("com.apple.disk_usage", "TotalDiskCapacity");
pub const FREE_SPACE: (&str, &str) = ("com.apple.disk_usage", "AmountDataAvailable");
/// Not what is free: it also counts what iOS could erase by itself.
const ERASABLE_SPACE: (&str, &str) = ("com.apple.disk_usage", "TotalDataAvailable");
/// App Store genre of every made-up app.
pub const PRODUCTIVITY: u32 = 6007;
const LOCKDOWN_PORT: u16 = 62078;
const SPRINGBOARD_PORT: u16 = 50_001;
const INSTALLATION_PORT: u16 = 50_002;
const FILES_PORT: u16 = 50_003;
const DIAGNOSTICS_PORT: u16 = 49_999;
/// Installed apps come in pieces of this size, as on the real iPhone.
const BROWSE_PIECE: usize = 10;

/// Public half of a key pair that was thrown away.
const DEVICE_PUBLIC_KEY: &str = "-----BEGIN RSA PUBLIC KEY-----
MIGJAoGBAMHVJMjlkN9c6USoE/B+G3rAzkzns3y0voyf11cwSi/g8uE8286qUc4M
+pJiF3dYHbngHc0JkVVK8ow8TGasuXHSEUeVyVfuldqf84hlQCSZIbWNsDgyUxZB
3cfW96ZtnG9EYfC9CWpAwQliQthnXZHBauUc7glyaKp0J15lFTMtAgMBAAE=
-----END RSA PUBLIC KEY-----
";

/// What the iPhone says when a computer asks to be trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustAnswer {
    /// The question is on the screen.
    Waiting,
    /// The person tapped "Don't Trust".
    Refused,
    /// The screen has to be unlocked before the question can show.
    Locked,
    Accepted,
}

/// What the iPhone does with the connection after it takes new screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteReply {
    /// Nothing, and the connection stays open.
    Silence,
    /// A reply with no content.
    Empty,
    /// It closes the connection.
    HangUp,
    /// It says why it did not take them.
    Refusal(&'static str),
}

/// Everything the pretend iPhone knows. Tests change it before or during a conversation.
#[derive(Debug)]
pub struct Phone {
    pub name: String,
    /// Who it says it is.
    pub udid: String,
    /// The identifier under which the USB service lists it.
    pub listed_as: String,
    pub locked: bool,
    /// How the USB service sees it, in the order it lists them.
    pub connections: Vec<&'static str>,
    /// Whether this computer holds a pairing record.
    pub has_record: bool,
    /// The computers whose keys it accepts.
    pub trusted_hosts: Vec<String>,
    /// Whether it says yes to new keys and then does not accept them.
    pub forgets_new_keys: bool,
    /// What to answer instead of starting a session.
    pub refuses_session: Option<&'static str>,
    pub trust_answer: TrustAnswer,
    /// What it tells when asked by domain and key.
    pub domains: BTreeMap<(&'static str, &'static str), Value>,
    pub screens: Value,
    pub metrics: Dictionary,
    pub apps: Vec<Dictionary>,
    pub icons: BTreeMap<String, Vec<u8>>,
    /// What it draws when asked for the wallpaper: the first screen, with the icons and their
    /// names.
    pub first_screen: Option<Vec<u8>>,
    /// What it tells about its battery, or nothing when it does not.
    pub battery: Option<Dictionary>,
    /// Its photos, by folder and by name.
    pub photos: BTreeMap<&'static str, BTreeMap<&'static str, Vec<u8>>>,
    /// The paths of the photos that are links to somewhere else.
    pub links: Vec<String>,
    /// What it answers instead of listing the photos.
    pub refuses_photos: Option<u64>,
    /// The files that were opened, in order.
    pub opened: Vec<String>,
    pub write_reply: WriteReply,
    /// Requests that never get an answer.
    pub ignores: Vec<&'static str>,
    /// A request that takes this long to get its answer.
    pub slow_to: Option<(&'static str, Duration)>,
    /// Requests that make it close the connection, each one once.
    pub hangs_up_on: Vec<&'static str>,
    /// What to answer to a removal instead of doing it.
    pub refuses_removal: Option<&'static str>,
    /// Every request it got, in order.
    pub requests: Vec<String>,
    /// The options sent with each list of apps.
    pub app_queries: Vec<Dictionary>,
}

impl Default for Phone {
    fn default() -> Self {
        Self {
            name: "iPhone de Teste".into(),
            udid: UDID.into(),
            listed_as: UDID.into(),
            locked: false,
            connections: vec!["USB"],
            has_record: true,
            trusted_hosts: vec![HOST_ON_RECORD.into()],
            forgets_new_keys: false,
            refuses_session: None,
            trust_answer: TrustAnswer::Waiting,
            domains: BTreeMap::from([
                (BATTERY, whole(82)),
                (TOTAL_SPACE, whole(128_000_000_000)),
                (FREE_SPACE, whole(10_700_000_000)),
                (ERASABLE_SPACE, whole(95_000_000_000)),
            ]),
            screens: sample_screens(),
            metrics: sample_metrics(),
            apps: sample_apps(),
            icons: BTreeMap::from([("com.example.notes".into(), b"png of notes".to_vec())]),
            first_screen: Some(b"png of the first screen".to_vec()),
            battery: None,
            photos: BTreeMap::new(),
            links: Vec::new(),
            refuses_photos: None,
            opened: Vec::new(),
            write_reply: WriteReply::Silence,
            ignores: Vec::new(),
            slow_to: None,
            hangs_up_on: Vec::new(),
            refuses_removal: None,
            requests: Vec::new(),
            app_queries: Vec::new(),
        }
    }
}

/// The running service. It stops with the test.
pub struct FakeUsb {
    pub address: SocketAddr,
    world: Arc<World>,
}

struct World {
    phone: Mutex<Phone>,
    record: Mutex<Vec<u8>>,
    acceptor: TlsAcceptor,
}

impl World {
    fn phone(&self) -> MutexGuard<'_, Phone> {
        self.phone.lock().unwrap()
    }
}

impl FakeUsb {
    pub async fn with(change: impl FnOnce(&mut Phone)) -> Self {
        let mut phone = Phone::default();
        change(&mut phone);
        let (record, acceptor) = credentials();
        let world = Arc::new(World {
            phone: Mutex::new(phone),
            record: Mutex::new(record),
            acceptor,
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let served = Arc::clone(&world);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve_usb(stream, Arc::clone(&served)));
            }
        });
        Self { address, world }
    }

    pub async fn start() -> Self {
        Self::with(|_| {}).await
    }

    pub fn phone(&self) -> MutexGuard<'_, Phone> {
        self.world.phone()
    }

    /// How many times the iPhone got a request.
    pub fn count(&self, request: &str) -> usize {
        self.phone()
            .requests
            .iter()
            .filter(|seen| *seen == request)
            .count()
    }

    /// Waits until the iPhone gets a request.
    pub async fn saw(&self, request: &str) {
        let seen = async {
            while self.count(request) == 0 {
                sleep(Duration::from_millis(5)).await;
            }
        };
        let seen = timeout(Duration::from_secs(3), seen).await;
        seen.unwrap_or_else(|_| panic!("{request} never came"));
    }

    pub fn config(&self) -> UsbConfig {
        UsbConfig {
            address: Some(self.address),
            ..quick_config()
        }
    }

    pub fn gateway(&self) -> UsbGateway {
        UsbGateway::new(self.config())
    }
}

/// Short limits, so that a test about silence does not take long.
pub fn quick_config() -> UsbConfig {
    UsbConfig {
        detection_timeout: Duration::from_millis(1_000),
        request_timeout: Duration::from_millis(1_500),
        write_reply_timeout: Duration::from_millis(150),
        ..UsbConfig::default()
    }
}

pub fn phone_id() -> DeviceId {
    DeviceId::new(UDID)
}

// ---------------------------------------------------------------- made-up content

pub fn dict<const N: usize>(fields: [(&str, Value); N]) -> Dictionary {
    fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

pub fn whole(value: i64) -> Value {
    Value::Integer(value.into())
}

pub fn moment(date: &str) -> Value {
    Value::Date(Date::from_xml_format(date).unwrap())
}

pub fn app_icon(bundle_id: &str, name: &str, modified: &str) -> Value {
    Value::Dictionary(dict([
        ("bundleIdentifier", text(bundle_id)),
        ("bundleVersion", text("1")),
        ("displayIdentifier", text(bundle_id)),
        ("displayName", text(name)),
        ("iconModDate", moment(modified)),
    ]))
}

/// An app that iOS removed to save space: the icon stays, with fewer fields.
pub fn offloaded_icon(bundle_id: &str, name: &str) -> Value {
    Value::Dictionary(dict([
        ("displayIdentifier", text(bundle_id)),
        ("displayName", text(name)),
    ]))
}

/// A widget as iOS 27 tells it. It has the list that folders have, but empty.
pub fn widget(app: &str, kind: &str, size: &str, id: &str) -> Value {
    Value::Dictionary(dict([
        ("allowsExternalSuggestions", Value::Boolean(true)),
        ("allowsSuggestions", Value::Boolean(true)),
        ("bundleIdentifier", text(&format!("{app}.WidgetExtension"))),
        ("containerBundleIdentifier", text(app)),
        ("displayIdentifier", text(id)),
        ("elementType", text("widget")),
        ("gridSize", text(size)),
        ("iconLists", screens(Vec::new())),
        ("iconType", text("custom")),
        ("widgetIdentifier", text(kind)),
    ]))
}

/// The same widget, or stack, after the person chose something in it.
pub fn chosen(widget: Value, choice: &str) -> Value {
    let mut fields = widget.into_dictionary().unwrap();
    fields.insert("userSelectedElementIdentifier".into(), text(choice));
    Value::Dictionary(fields)
}

/// Widgets of these apps, one over the other in the same place.
pub fn widget_stack(apps: &[&str], size: &str, id: &str) -> Value {
    let element = |(index, app): (usize, &&str)| {
        Value::Dictionary(dict([
            ("bundleIdentifier", text(&format!("{app}.WidgetExtension"))),
            ("containerBundleIdentifier", text(app)),
            ("elementType", text("widget")),
            ("uniqueIdentifier", text(&format!("{id}-{index}"))),
            ("widgetIdentifier", text("Summary")),
        ]))
    };
    let elements = apps.iter().enumerate().map(element).collect();
    Value::Dictionary(dict([
        ("allowsExternalSuggestions", Value::Boolean(true)),
        ("allowsSuggestions", Value::Boolean(true)),
        ("displayIdentifier", text(id)),
        ("elements", Value::Array(elements)),
        ("gridSize", text(size)),
        ("iconLists", screens(Vec::new())),
        ("iconType", text("custom")),
    ]))
}

pub fn screens(lists: Vec<Vec<Value>>) -> Value {
    Value::Array(lists.into_iter().map(Value::Array).collect())
}

pub fn sample_screens() -> Value {
    let day = "2026-11-02T10:20:30Z";
    screens(vec![
        vec![app_icon("com.apple.mobilephone", "Telefone", day)],
        vec![
            app_icon("com.example.notes", "Notas", day),
            offloaded_icon("com.example.old", "Antigo"),
            Value::Dictionary(dict([
                ("displayName", text("Jogos")),
                (
                    "iconLists",
                    screens(vec![vec![app_icon("com.example.game", "Jogo", day)]]),
                ),
                ("listType", text("folder")),
            ])),
        ],
        vec![
            widget("com.example.notes", "Latest", "small", "WIDGET-1"),
            chosen(
                widget("com.example.notes", "Latest", "small", "WIDGET-2"),
                "CHOICE-2",
            ),
            widget_stack(
                &["com.example.notes", "com.example.game"],
                "medium",
                "STACK-1",
            ),
        ],
    ])
}

fn sample_metrics() -> Dictionary {
    dict([
        ("homeScreenHeight", Value::Real(932.0)),
        ("homeScreenIconColumns", whole(5)),
        ("homeScreenIconDockMaxCount", whole(6)),
        ("homeScreenIconFolderColumns", whole(3)),
        ("homeScreenIconFolderMaxPages", whole(12)),
        ("homeScreenIconFolderRows", whole(3)),
        ("homeScreenIconMaxPages", whole(11)),
        ("homeScreenIconRows", whole(7)),
        ("homeScreenWidth", Value::Real(430.0)),
    ])
}

pub fn installed(bundle_id: &str, name: &str, app_bytes: u64, data_bytes: u64) -> Dictionary {
    dict([
        ("ApplicationType", text("User")),
        ("CFBundleDisplayName", text(name)),
        ("CFBundleIdentifier", text(bundle_id)),
        ("CFBundleShortVersionString", text("1.0")),
        ("DynamicDiskUsage", Value::Integer(data_bytes.into())),
        ("Path", text("/private/var/containers/made-up")),
        ("StaticDiskUsage", Value::Integer(app_bytes.into())),
        ("iTunesMetadata", Value::Data(store_metadata())),
    ])
}

/// A property list inside another, as it comes from the iPhone.
fn store_metadata() -> Vec<u8> {
    xml(&Value::Dictionary(dict([
        ("genreId", Value::Integer(PRODUCTIVITY.into())),
        ("itemName", text("made-up item")),
    ])))
}

pub fn offloaded(bundle_id: &str, name: &str, data_bytes: u64) -> Dictionary {
    let mut app = installed(bundle_id, name, 0, data_bytes);
    app.insert("IsDemotedApp".into(), Value::Boolean(true));
    app.insert("IsPlaceholder".into(), Value::Boolean(true));
    app
}

fn sample_apps() -> Vec<Dictionary> {
    let mut settings = installed("com.apple.Preferences", "Ajustes", 10, 10);
    settings.insert("ApplicationType".into(), text("System"));
    vec![
        installed("com.example.notes", "Notas", 50_000, 2_000),
        installed("com.example.game", "Jogo", 900_000, 70_000),
        offloaded("com.example.old", "Antigo", 30_000),
        settings,
    ]
}

// ---------------------------------------------------------------- pairing

/// A pairing record and a TLS identity, both created for this run.
#[allow(
    deprecated,
    reason = "a made-up iPhone needs no post-quantum algorithms"
)]
fn credentials() -> (Vec<u8>, TlsAcceptor) {
    let pair = rcgen::generate_simple_self_signed(["Device".to_owned()]).unwrap();
    let certificate = Value::Data(pair.cert.pem().into_bytes());
    let private_key = Value::Data(pair.signing_key.serialize_pem().into_bytes());
    let record = dict([
        ("DeviceCertificate", certificate.clone()),
        ("EscrowBag", Value::Data(b"escrow".to_vec())),
        ("HostCertificate", certificate.clone()),
        ("HostID", text(HOST_ON_RECORD)),
        ("HostPrivateKey", private_key.clone()),
        ("RootCertificate", certificate),
        ("RootPrivateKey", private_key),
        ("SystemBUID", text("SYSTEM-BUID")),
        ("WiFiMACAddress", text("00:00:00:00:00:00")),
    ]);
    let key = PrivateKeyDer::try_from(pair.signing_key.serialize_der()).unwrap();
    let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_protocol_versions(DEFAULT_VERSIONS)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![pair.cert.der().clone()], key)
        .unwrap();
    (
        xml(&Value::Dictionary(record)),
        TlsAcceptor::from(Arc::new(config)),
    )
}

// ---------------------------------------------------------------- USB service

async fn serve_usb(mut stream: TcpStream, world: Arc<World>) {
    while let Some((tag, request)) = read_usb(&mut stream).await {
        let kind = string(&request, "MessageType");
        let result = |number: i64| {
            dict([
                ("MessageType", text("Result")),
                ("Number", Value::Integer(number.into())),
            ])
        };
        let reply = match kind.as_str() {
            "ListDevices" => dict([("DeviceList", device_list(&world))]),
            "ReadBUID" => dict([("BUID", text("SYSTEM-BUID"))]),
            "ReadPairRecord" if world.phone().has_record => {
                let record = world.record.lock().unwrap().clone();
                dict([("PairRecordData", Value::Data(record))])
            }
            "ReadPairRecord" => result(2),
            "SavePairRecord" => {
                let record = request.get("PairRecordData").and_then(Value::as_data);
                *world.record.lock().unwrap() = record.unwrap().to_vec();
                let mut phone = world.phone();
                phone.requests.push(kind);
                phone.has_record = true;
                result(0)
            }
            "Connect" if world.phone().connections.is_empty() => result(2),
            "Connect" => {
                let port = request.get("PortNumber").unwrap();
                let port = u16::try_from(port.as_unsigned_integer().unwrap()).unwrap();
                write_usb(&mut stream, tag, &result(0)).await;
                return serve_port(stream, u16::from_be(port), world).await;
            }
            other => panic!("the USB service does not know {other}"),
        };
        write_usb(&mut stream, tag, &reply).await;
    }
}

fn device_list(world: &World) -> Value {
    let phone = world.phone();
    let devices = phone
        .connections
        .iter()
        .enumerate()
        .map(|(index, connection)| {
            let id = Value::Integer((index as i64 + 1).into());
            let mut properties = dict([
                ("ConnectionType", text(connection)),
                ("DeviceID", id.clone()),
                ("SerialNumber", text(&phone.listed_as)),
            ]);
            if *connection == "Network" {
                let family = if cfg!(target_os = "macos") {
                    0x10
                } else {
                    0x02
                };
                let mut address = vec![family, 2, 0, 0, 192, 0, 2, 7];
                address.resize(16, 0);
                properties.insert("NetworkAddress".into(), Value::Data(address));
            }
            Value::Dictionary(dict([
                ("DeviceID", id),
                ("MessageType", text("Attached")),
                ("Properties", Value::Dictionary(properties)),
            ]))
        })
        .collect();
    Value::Array(devices)
}

async fn read_usb(stream: &mut TcpStream) -> Option<(u32, Dictionary)> {
    let mut header = [0; 16];
    stream.read_exact(&mut header).await.ok()?;
    let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
    let mut body = vec![0; word(0) as usize - header.len()];
    stream.read_exact(&mut body).await.ok()?;
    Some((word(12), plist::from_bytes(&body).unwrap()))
}

async fn write_usb(stream: &mut TcpStream, tag: u32, reply: &Dictionary) {
    let body = xml(&Value::Dictionary(reply.clone()));
    let mut packet = Vec::new();
    for word in [body.len() as u32 + 16, 1, 8, tag] {
        packet.extend(word.to_le_bytes());
    }
    packet.extend(body);
    let _ = stream.write_all(&packet).await;
}

// ---------------------------------------------------------------- iPhone

trait Wire: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Wire for T {}

async fn serve_port(mut stream: TcpStream, port: u16, world: Arc<World>) {
    match port {
        LOCKDOWN_PORT => {
            if lockdown(&mut stream, &world, false).await {
                let Ok(mut secure) = world.acceptor.accept(stream).await else {
                    return;
                };
                lockdown(&mut secure, &world, true).await;
            }
        }
        SPRINGBOARD_PORT | INSTALLATION_PORT | FILES_PORT | DIAGNOSTICS_PORT => {
            let Ok(mut secure) = world.acceptor.accept(stream).await else {
                return;
            };
            match port {
                SPRINGBOARD_PORT => springboard(&mut secure, &world).await,
                INSTALLATION_PORT => installation(&mut secure, &world).await,
                DIAGNOSTICS_PORT => diagnostics(&mut secure, &world).await,
                _ => files(&mut secure, &world).await,
            }
        }
        other => panic!("the iPhone does not listen on {other}"),
    }
}

/// Notes the request and says whether the conversation goes on.
async fn takes(world: &World, request: &str) -> bool {
    let (silent, delay, hangs_up) = {
        let mut phone = world.phone();
        phone.requests.push(request.to_owned());
        let silent = phone.ignores.contains(&request);
        let delay = phone.slow_to.filter(|(name, _)| *name == request);
        let at = phone.hangs_up_on.iter().position(|name| *name == request);
        let hangs_up = at.map(|at| phone.hangs_up_on.remove(at)).is_some();
        (silent, delay, hangs_up)
    };
    if silent {
        std::future::pending::<()>().await;
    }
    if let Some((_, delay)) = delay {
        sleep(delay).await;
    }
    !hangs_up
}

/// Answers until the connection ends. Returns `true` when it has to become secure.
async fn lockdown(stream: &mut impl Wire, world: &World, secure: bool) -> bool {
    while let Some(request) = read(stream).await {
        let (kind, key) = (string(&request, "Request"), string(&request, "Key"));
        if !takes(world, &kind).await || (kind == "GetValue" && !takes(world, &key).await) {
            return false;
        }
        let failure = |error: &str| dict([("Request", text(&kind)), ("Error", text(error))]);
        let (refusal, trust_answer) = {
            let phone = world.phone();
            (phone.refuses_session, phone.trust_answer)
        };
        let reply = match kind.as_str() {
            "GetValue" => match lockdown_value(world, &string(&request, "Domain"), &key, secure) {
                Ok(value) => dict([
                    ("Key", text(&key)),
                    ("Request", text(&kind)),
                    ("Value", value),
                ]),
                Err(error) => failure(error),
            },
            "StartSession" if refusal.is_some() => failure(refusal.unwrap_or_default()),
            "StartSession" if trusts(world, &request) => {
                let reply = dict([
                    ("EnableSessionSSL", Value::Boolean(true)),
                    ("Request", text(&kind)),
                    ("SessionID", text("SESSION")),
                ]);
                write(stream, &Value::Dictionary(reply)).await;
                return true;
            }
            "StartSession" => failure("InvalidHostID"),
            "StartService" => {
                assert!(secure, "services only start inside a session");
                let port = match string(&request, "Service").as_str() {
                    "com.apple.springboardservices" => SPRINGBOARD_PORT,
                    "com.apple.mobile.installation_proxy" => INSTALLATION_PORT,
                    "com.apple.afc" => FILES_PORT,
                    "com.apple.mobile.diagnostics_relay" => DIAGNOSTICS_PORT,
                    other => panic!("the iPhone does not know the service {other}"),
                };
                dict([
                    ("EnableServiceSSL", Value::Boolean(true)),
                    ("Port", Value::Integer(i64::from(port).into())),
                    ("Request", text(&kind)),
                ])
            }
            "Pair" => match trust_answer {
                TrustAnswer::Waiting => failure("PairingDialogResponsePending"),
                TrustAnswer::Refused => failure("UserDeniedPairing"),
                TrustAnswer::Locked => failure("PasswordProtected"),
                TrustAnswer::Accepted => {
                    let record = request.get("PairRecord").unwrap();
                    let host = string(record.as_dictionary().unwrap(), "HostID");
                    let mut phone = world.phone();
                    if !phone.forgets_new_keys {
                        phone.trusted_hosts.push(host);
                    }
                    dict([
                        ("EscrowBag", Value::Data(b"new escrow".to_vec())),
                        ("Request", text(&kind)),
                    ])
                }
            },
            other => panic!("lockdown does not know {other}"),
        };
        write(stream, &Value::Dictionary(reply)).await;
    }
    false
}

fn trusts(world: &World, request: &Dictionary) -> bool {
    let host = string(request, "HostID");
    world.phone().trusted_hosts.contains(&host)
}

fn lockdown_value(
    world: &World,
    domain: &str,
    key: &str,
    secure: bool,
) -> Result<Value, &'static str> {
    let phone = world.phone();
    if !domain.is_empty() {
        assert!(secure, "{domain} is only for who it trusts");
        let value = phone.domains.get(&(domain, key));
        return value.cloned().ok_or("MissingValue");
    }
    match key {
        "DeviceName" => Ok(text(&phone.name)),
        "ProductType" => Ok(text("iPhone17,1")),
        "ProductVersion" => Ok(text("27.3")),
        "DevicePublicKey" => Ok(Value::Data(DEVICE_PUBLIC_KEY.as_bytes().to_vec())),
        "WiFiAddress" => Ok(text("00:00:00:00:00:00")),
        "UniqueDeviceID" => Ok(text(&phone.udid)),
        "PasswordProtected" if secure => Ok(Value::Boolean(phone.locked)),
        "PasswordProtected" => Err("GetProhibited"),
        other => panic!("nobody told the iPhone about the value {other}"),
    }
}

async fn springboard(stream: &mut impl Wire, world: &World) {
    while let Some(request) = read(stream).await {
        let kind = string(&request, "command");
        if !takes(world, &kind).await {
            return;
        }
        let reply = match kind.as_str() {
            "getIconState" => {
                assert_eq!(string(&request, "formatVersion"), "2");
                world.phone().screens.clone()
            }
            "setIconState" => {
                assert_eq!(string(&request, "formatVersion"), "2");
                let reply = {
                    let mut phone = world.phone();
                    let screens = request.get("iconState").unwrap();
                    // A locked iPhone, or a date with fractions of a second, makes it ignore
                    // the request without saying so.
                    let refused = matches!(phone.write_reply, WriteReply::Refusal(_));
                    if !phone.locked && !refused && !has_fractions(screens) {
                        phone.screens = kept(screens.clone());
                    }
                    phone.write_reply
                };
                match reply {
                    WriteReply::Silence => {}
                    WriteReply::Empty => stream.write_all(&[0; 4]).await.unwrap(),
                    WriteReply::HangUp => return,
                    WriteReply::Refusal(reason) => {
                        let refusal = dict([("Error", text(reason))]);
                        write(stream, &Value::Dictionary(refusal)).await;
                    }
                }
                continue;
            }
            "getHomeScreenIconMetrics" => Value::Dictionary(world.phone().metrics.clone()),
            "getIconPNGData" => {
                let icon = string(&request, "bundleId");
                picture(world.phone().icons.get(&icon).cloned())
            }
            "getWallpaperPreviewImage" => {
                assert_eq!(string(&request, "wallpaperName"), "homescreen");
                picture(world.phone().first_screen.clone())
            }
            other => panic!("SpringBoard does not know {other}"),
        };
        write(stream, &reply).await;
    }
}

/// What the iPhone keeps of the screens that it takes.
///
/// It tells what was chosen in a widget in one field and looks for it in another. When the
/// widget comes without the second one, the choice is gone.
fn kept(mut screens: Value) -> Value {
    let items = screens.as_array_mut().unwrap().iter_mut();
    let items = items.flat_map(|list| list.as_array_mut().unwrap());
    for item in items.filter_map(Value::as_dictionary_mut) {
        if item.contains_key("widgetIdentifier") {
            item.remove("userSelectedElementIdentifier");
            if let Some(choice) = item.remove("uniqueIdentifier") {
                item.insert("userSelectedElementIdentifier".into(), choice);
            }
        }
    }
    screens
}

fn picture(png: Option<Vec<u8>>) -> Value {
    Value::Dictionary(match png {
        Some(png) => dict([("pngData", Value::Data(png))]),
        None => Dictionary::new(),
    })
}

fn has_fractions(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(has_fractions),
        Value::Dictionary(fields) => fields.values().any(has_fractions),
        Value::Date(date) => date.to_xml_format().contains('.'),
        _ => false,
    }
}

/// It only knows one question: the others would restart it or turn it off.
async fn diagnostics(stream: &mut impl Wire, world: &World) {
    while let Some(request) = read(stream).await {
        let kind = string(&request, "Request");
        assert_eq!(kind, "IORegistry");
        assert_eq!(string(&request, "EntryClass"), "IOPMPowerSource");
        if !takes(world, &kind).await {
            return;
        }
        let reply = match world.phone().battery.clone() {
            Some(battery) => {
                let registry = dict([("IORegistry", Value::Dictionary(battery))]);
                dict([
                    ("Status", text("Success")),
                    ("Diagnostics", Value::Dictionary(registry)),
                ])
            }
            None => dict([("Status", text("UnknownRequest"))]),
        };
        write(stream, &Value::Dictionary(reply)).await;
    }
}

async fn installation(stream: &mut impl Wire, world: &World) {
    while let Some(request) = read(stream).await {
        let kind = string(&request, "Command");
        if !takes(world, &kind).await {
            return;
        }
        match kind.as_str() {
            "Browse" => {
                let options = request.get("ClientOptions").unwrap();
                let options = options.as_dictionary().unwrap().clone();
                let apps = browse(&world.phone().apps, &options);
                world.phone().app_queries.push(options);
                for piece in apps.chunks(BROWSE_PIECE) {
                    let reply = dict([
                        ("CurrentList", Value::Array(piece.to_vec())),
                        ("Status", text("BrowsingApplications")),
                    ]);
                    write(stream, &Value::Dictionary(reply)).await;
                }
                let end = dict([
                    ("CurrentList", Value::Array(Vec::new())),
                    ("Status", text("Complete")),
                ]);
                write(stream, &Value::Dictionary(end)).await;
            }
            "Uninstall" => {
                let id = string(&request, "ApplicationIdentifier");
                let refusal = world.phone().refuses_removal;
                let reply = match refusal {
                    Some(reason) => dict([
                        ("Error", text(reason)),
                        ("ErrorDescription", text("made-up reason")),
                    ]),
                    None => {
                        let progress = dict([
                            ("PercentComplete", Value::Integer(50.into())),
                            ("Status", text("RemovingApplication")),
                        ]);
                        write(stream, &Value::Dictionary(progress)).await;
                        let mut phone = world.phone();
                        phone
                            .apps
                            .retain(|app| string(app, "CFBundleIdentifier") != id);
                        dict([("Status", text("Complete"))])
                    }
                };
                write(stream, &Value::Dictionary(reply)).await;
            }
            other => panic!("the installation service does not know {other}"),
        }
    }
}

/// Applies the options as the real service does.
fn browse(apps: &[Dictionary], options: &Dictionary) -> Vec<Value> {
    let on = |key: &str| options.get(key).and_then(Value::as_boolean) == Some(true);
    let list = |key: &str| -> Option<Vec<String>> {
        let values = options.get(key)?.as_array()?;
        let names = values.iter().filter_map(Value::as_string);
        Some(names.map(str::to_owned).collect())
    };
    let (kind, ids, attributes) = (
        string(options, "ApplicationType"),
        list("BundleIDs"),
        list("ReturnAttributes"),
    );
    apps.iter()
        .filter(|app| kind == "Any" || string(app, "ApplicationType") == kind)
        .filter(|app| on("ShowPlaceholders") || !app.contains_key("IsPlaceholder"))
        .filter(|app| {
            let id = string(app, "CFBundleIdentifier");
            ids.as_ref().is_none_or(|ids| ids.contains(&id))
        })
        .map(|app| {
            let wanted = |key: &String| {
                attributes
                    .as_ref()
                    .is_none_or(|attributes| attributes.contains(key))
            };
            let fields = app.iter().filter(|(key, _)| wanted(key));
            Value::Dictionary(fields.map(|(k, v)| (k.clone(), v.clone())).collect())
        })
        .collect()
}

// ---------------------------------------------------------------- files

const AFC_MAGIC: &[u8] = b"CFA6LPAA";
const AFC_NOT_FOUND: u64 = 8;
const AFC_ONLY_READ: u64 = 1;

/// Answers about the photos. It knows no request that would change something.
async fn files(stream: &mut impl Wire, world: &World) {
    // The only file that is open, and how much of it was read.
    let mut open: Option<(Vec<u8>, usize)> = None;
    while let Some((number, operation, asked)) = read_afc(stream).await {
        let path = |from: usize| String::from_utf8(asked[from..].to_vec()).unwrap();
        let word = |at: usize| u64::from_le_bytes(asked[at..at + 8].try_into().unwrap());
        let name = match operation {
            3 => "ReadDir",
            10 => "GetFileInfo",
            13 => "FileOpen",
            15 => "FileRead",
            17 => "FileSeek",
            20 => "FileClose",
            other => panic!("the operation {other} is not one that only reads"),
        };
        if !takes(world, name).await {
            return;
        }
        let refusal = |code: u64| (1, code.to_le_bytes().to_vec(), Vec::new());
        let names = |names: Vec<&str>| (2, Vec::new(), (names.join("\0") + "\0").into_bytes());
        let (operation, head, body) = match name {
            "ReadDir" => {
                let phone = world.phone();
                let path = path(0);
                let folder = path.strip_prefix("/DCIM").unwrap().trim_matches('/');
                let mut inside = vec![".", ".."];
                if let Some(code) = phone.refuses_photos {
                    refusal(code)
                } else if folder.is_empty() {
                    inside.extend(phone.photos.keys());
                    names(inside)
                } else if let Some(files) = phone.photos.get(folder) {
                    inside.extend(files.keys());
                    names(inside)
                } else {
                    refusal(AFC_NOT_FOUND)
                }
            }
            "GetFileInfo" => match photo(world, &path(0)) {
                Some(photo) => {
                    let is_link = world.phone().links.contains(&path(0));
                    let kind = if is_link { "S_IFLNK" } else { "S_IFREG" };
                    let size = photo.len().to_string();
                    names(vec![
                        "st_size",
                        &size,
                        "st_mtime",
                        "1790000000000000000",
                        "st_ifmt",
                        kind,
                    ])
                }
                None => refusal(AFC_NOT_FOUND),
            },
            "FileOpen" => {
                assert_eq!(word(0), AFC_ONLY_READ);
                world.phone().opened.push(path(8));
                match photo(world, &path(8)) {
                    Some(photo) => {
                        open = Some((photo, 0));
                        (14, 7_u64.to_le_bytes().to_vec(), Vec::new())
                    }
                    None => refusal(AFC_NOT_FOUND),
                }
            }
            "FileRead" => {
                let (photo, at) = open.as_mut().unwrap();
                let end = photo.len().min(*at + word(8) as usize);
                let piece = photo[*at..end].to_vec();
                *at = end;
                (2, Vec::new(), piece)
            }
            "FileSeek" => {
                let (_, at) = open.as_mut().unwrap();
                assert_eq!(word(8), 0, "from the start");
                *at = word(16) as usize;
                refusal(0)
            }
            _ => {
                open = None;
                refusal(0)
            }
        };
        let whole = 40 + head.len() as u64;
        let mut message = AFC_MAGIC.to_vec();
        for word in [whole + body.len() as u64, whole, number, operation] {
            message.extend(word.to_le_bytes());
        }
        message.extend(head);
        message.extend(body);
        let _ = stream.write_all(&message).await;
        let _ = stream.flush().await;
    }
}

fn photo(world: &World, path: &str) -> Option<Vec<u8>> {
    let (folder, name) = path.strip_prefix("/DCIM/")?.split_once('/')?;
    world.phone().photos.get(folder)?.get(name).cloned()
}

/// The number of a request, what it asks for and about what.
async fn read_afc(stream: &mut impl Wire) -> Option<(u64, u64, Vec<u8>)> {
    let mut header = [0; 40];
    stream.read_exact(&mut header).await.ok()?;
    assert_eq!(&header[..8], AFC_MAGIC);
    let word = |at: usize| u64::from_le_bytes(header[at..at + 8].try_into().unwrap());
    let mut asked = vec![0; word(8) as usize - header.len()];
    stream.read_exact(&mut asked).await.ok()?;
    Some((word(24), word(32), asked))
}

// ---------------------------------------------------------------- property lists on the wire

async fn read(stream: &mut impl Wire) -> Option<Dictionary> {
    let size = stream.read_u32().await.ok()?;
    let mut body = vec![0; size as usize];
    stream.read_exact(&mut body).await.ok()?;
    Some(plist::from_bytes(&body).unwrap())
}

async fn write(stream: &mut impl Wire, reply: &Value) {
    let body = xml(reply);
    let mut message = (body.len() as u32).to_be_bytes().to_vec();
    message.extend(body);
    // The other side may have given up already, which is what some tests are about.
    let _ = stream.write_all(&message).await;
    let _ = stream.flush().await;
}

fn xml(value: &Value) -> Vec<u8> {
    let mut bytes = Vec::new();
    value.to_writer_xml(&mut bytes).unwrap();
    bytes
}

fn string(fields: &Dictionary, key: &str) -> String {
    let value = fields.get(key).and_then(Value::as_string);
    value.unwrap_or_default().to_owned()
}
