use crate::crypto::{decrypt_nostr_ticket, encrypt_nostr_ticket, nostr_room_tag};
use crate::protocol::now_epoch_ms;
use futures_util::{SinkExt, StreamExt};
use k256::schnorr::{Signature as SchnorrSignature, SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::{lookup_host, UdpSocket};
use tokio::sync::{mpsc, Mutex, Notify};
use tokio_tungstenite::tungstenite::Message;

pub const STUN_SERVERS: [&str; 3] = [
    "stun.cloudflare.com:3478",
    "stun.l.google.com:19302",
    "stun1.l.google.com:19302",
];

pub const NOSTR_RELAYS: [&str; 4] = [
    "wss://nos.lol",
    "wss://relay.primal.net",
    "wss://nostr.mom",
    "wss://relay.damus.io",
];

pub const NOSTR_KIND_SENKRON: u16 = 25872;
pub const NOSTR_TICKET_MAX_SKEW_MS: i64 = 120_000;

pub const SKP2_MAGIC: &[u8; 4] = b"SKP2";
pub const SKP2_MTU: usize = 1200;
pub const SKP2_MSG_PUNCH: u8 = 0x01;
pub const SKP2_MSG_PUNCH_ACK: u8 = 0x02;
pub const SKP2_MSG_RELIABLE: u8 = 0x03;
pub const SKP2_MSG_ACK: u8 = 0x04;
pub const SKP2_MSG_MEDIA_FRAG: u8 = 0x05;
pub const SKP2_MSG_KEEPALIVE: u8 = 0x06;

pub const SKP2_RELIABLE_HEADER_LEN: usize = 18;
pub const SKP2_RELIABLE_MAX_CHUNK: usize = SKP2_MTU - SKP2_RELIABLE_HEADER_LEN; // 1182 B
pub const SKP2_MEDIA_HEADER_LEN: usize = 14;
pub const SKP2_MEDIA_MAX_CHUNK: usize = SKP2_MTU - SKP2_MEDIA_HEADER_LEN; // 1186 B

pub const SKP2_MEDIA_KIND_SKSC: u8 = 1;
pub const SKP2_MEDIA_KIND_SKAU: u8 = 2;

const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
const STUN_BINDING_REQUEST: u16 = 0x0001;
const STUN_BINDING_RESPONSE: u16 = 0x0101;
const STUN_ATTR_MAPPED_ADDRESS: u16 = 0x0001;
const STUN_ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuitabilityStatus {
    DirectReady,
    Restricted,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuitabilityReport {
    pub status: SuitabilityStatus,
    pub public_ip: Option<String>,
    pub public_port: Option<u16>,
    pub rtt_ms: Option<u32>,
    pub nat_label: String,
    pub servers_replied: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StunMapping {
    pub server: String,
    pub mapped_addr: SocketAddr,
    pub rtt_ms: u32,
}

/// Builds a 20-byte RFC 5389 STUN Binding Request with a random 96-bit transaction ID.
pub fn build_stun_binding_request(tx_id: &[u8; 12]) -> [u8; 20] {
    let mut pkt = [0u8; 20];
    pkt[0..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
    pkt[2..4].copy_from_slice(&0u16.to_be_bytes());
    pkt[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    pkt[8..20].copy_from_slice(tx_id);
    pkt
}

/// Parses an RFC 5389 STUN Binding Success Response, extracting `XOR-MAPPED-ADDRESS` (or `MAPPED-ADDRESS`).
pub fn parse_stun_binding_response(buf: &[u8], expected_tx_id: &[u8; 12]) -> Result<SocketAddr, String> {
    if buf.len() < 20 {
        return Err("STUN yanıtı 20 bayttan kısa".to_string());
    }
    let msg_type = u16::from_be_bytes([buf[0], buf[1]]);
    let msg_len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
    let cookie = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
    if msg_type != STUN_BINDING_RESPONSE {
        return Err(format!("Beklenmeyen STUN mesaj tipi: 0x{msg_type:04x}"));
    }
    if cookie != STUN_MAGIC_COOKIE {
        return Err("Geçersiz STUN sihirli çerez".to_string());
    }
    if &buf[8..20] != expected_tx_id {
        return Err("STUN işlem kimliği eşleşmedi".to_string());
    }
    if buf.len() < 20 + msg_len {
        return Err("STUN mesaj uzunluğu kesik".to_string());
    }

    let attrs = &buf[20..20 + msg_len];
    let mut offset = 0usize;
    let mut fallback_mapped: Option<SocketAddr> = None;

    while offset + 4 <= attrs.len() {
        let attr_type = u16::from_be_bytes([attrs[offset], attrs[offset + 1]]);
        let attr_len = u16::from_be_bytes([attrs[offset + 2], attrs[offset + 3]]) as usize;
        offset += 4;
        if offset + attr_len > attrs.len() {
            break;
        }
        let val = &attrs[offset..offset + attr_len];
        if attr_type == STUN_ATTR_XOR_MAPPED_ADDRESS {
            if let Some(addr) = parse_stun_address(val, true, expected_tx_id) {
                return Ok(addr);
            }
        } else if attr_type == STUN_ATTR_MAPPED_ADDRESS && fallback_mapped.is_none() {
            fallback_mapped = parse_stun_address(val, false, expected_tx_id);
        }
        let padded = (attr_len + 3) & !3;
        offset = offset.saturating_add(padded);
    }

    fallback_mapped.ok_or_else(|| "STUN yanıtında eşlenen adres bulunamadı".to_string())
}

fn parse_stun_address(val: &[u8], xor: bool, tx_id: &[u8; 12]) -> Option<SocketAddr> {
    if val.len() < 4 {
        return None;
    }
    let family = val[1];
    let raw_port = u16::from_be_bytes([val[2], val[3]]);
    let port = if xor {
        raw_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16)
    } else {
        raw_port
    };
    if family == 0x01 && val.len() >= 8 {
        let raw_ip = u32::from_be_bytes([val[4], val[5], val[6], val[7]]);
        let ip = if xor {
            Ipv4Addr::from(raw_ip ^ STUN_MAGIC_COOKIE)
        } else {
            Ipv4Addr::from(raw_ip)
        };
        Some(SocketAddr::new(IpAddr::V4(ip), port))
    } else if family == 0x02 && val.len() >= 20 {
        let mut ip_bytes = [0u8; 16];
        ip_bytes.copy_from_slice(&val[4..20]);
        if xor {
            let cookie_bytes = STUN_MAGIC_COOKIE.to_be_bytes();
            for i in 0..4 {
                ip_bytes[i] ^= cookie_bytes[i];
            }
            for i in 0..12 {
                ip_bytes[4 + i] ^= tx_id[i];
            }
        }
        Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip_bytes)), port))
    } else {
        None
    }
}

/// Queries all configured STUN servers concurrently from the same bound UDP socket.
pub async fn probe_stun_with_socket(
    udp: &UdpSocket,
    per_server_timeout: Duration,
) -> Vec<StunMapping> {
    let lookups = STUN_SERVERS.iter().map(|&server| async move {
        let res = tokio::time::timeout(Duration::from_millis(1200), lookup_host(server)).await;
        let target = res
            .ok()
            .and_then(|r| r.ok())
            .and_then(|addrs| addrs.into_iter().find(|a| a.is_ipv4()));
        (server, target)
    });
    let resolved = futures_util::future::join_all(lookups).await;

    let mut pending: Vec<([u8; 12], &'static str, Instant)> =
        Vec::with_capacity(STUN_SERVERS.len());
    for (server, target_opt) in resolved {
        let Some(target) = target_opt else {
            continue;
        };
        let mut tx_id = [0u8; 12];
        OsRng.fill_bytes(&mut tx_id);
        let req = build_stun_binding_request(&tx_id);
        let started = Instant::now();
        if udp.send_to(&req, target).await.is_ok() {
            pending.push((tx_id, server, started));
        }
    }
    if pending.is_empty() {
        return Vec::new();
    }

    let mut results = Vec::with_capacity(pending.len());
    let mut buf = [0u8; 1024];
    let deadline = Instant::now() + per_server_timeout;
    while !pending.is_empty() && Instant::now() < deadline {
        let rem = deadline.saturating_duration_since(Instant::now());
        let Ok(Ok((len, _src))) = tokio::time::timeout(rem, udp.recv_from(&mut buf)).await else {
            break;
        };
        if let Some((pos, mapped)) = pending.iter().enumerate().find_map(|(idx, (tx_id, _, _))| {
            parse_stun_binding_response(&buf[..len], tx_id)
                .ok()
                .map(|m| (idx, m))
        }) {
            let (_, server, started) = pending.remove(pos);
            results.push(StunMapping {
                server: server.to_string(),
                mapped_addr: mapped,
                rtt_ms: started.elapsed().as_millis().max(1) as u32,
            });
        }
    }

    results
}

/// Classifies NAT/internet suitability from STUN mappings obtained over one UDP socket.
pub fn classify_stun_mappings(mappings: &[StunMapping]) -> SuitabilityReport {
    if mappings.is_empty() {
        return SuitabilityReport {
            status: SuitabilityStatus::Blocked,
            public_ip: None,
            public_port: None,
            rtt_ms: None,
            nat_label: "STUN yanıtı alınamadı".to_string(),
            servers_replied: 0,
        };
    }

    let avg_rtt = (mappings.iter().map(|m| m.rtt_ms as u64).sum::<u64>() / mappings.len() as u64)
        .max(1) as u32;
    let first = mappings[0].mapped_addr;
    let same_ip = mappings.iter().all(|m| m.mapped_addr.ip() == first.ip());
    let same_port = mappings.iter().all(|m| m.mapped_addr.port() == first.port());

    if mappings.len() >= 2 && same_ip && same_port {
        SuitabilityReport {
            status: SuitabilityStatus::DirectReady,
            public_ip: Some(first.ip().to_string()),
            public_port: Some(first.port()),
            rtt_ms: Some(avg_rtt),
            nat_label: format!("NAT tipi: Konik · Gecikme: {avg_rtt} ms"),
            servers_replied: mappings.len(),
        }
    } else {
        let kind = if mappings.len() >= 2 && !same_port {
            "Simetrik"
        } else {
            "Tek Sunucu"
        };
        SuitabilityReport {
            status: SuitabilityStatus::Restricted,
            public_ip: Some(first.ip().to_string()),
            public_port: Some(first.port()),
            rtt_ms: Some(avg_rtt),
            nat_label: format!("NAT tipi: {kind} · Gecikme: {avg_rtt} ms"),
            servers_replied: mappings.len(),
        }
    }
}

/// Runs the 1-click connection suitability test using a fresh ephemeral UDP socket.
pub async fn run_suitability_test() -> SuitabilityReport {
    let Ok(udp) = UdpSocket::bind("0.0.0.0:0").await else {
        return SuitabilityReport {
            status: SuitabilityStatus::Blocked,
            public_ip: None,
            public_port: None,
            rtt_ms: None,
            nat_label: "Yerel UDP soketi açılamadı".to_string(),
            servers_replied: 0,
        };
    };
    let mappings = probe_stun_with_socket(&udp, Duration::from_millis(1200)).await;
    classify_stun_mappings(&mappings)
}

// ---- NIP-01 Nostr Signaling (`kind: 25872`) ----

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NostrTicket {
    pub v: u8,
    pub from: String,
    pub role: String, // "offer" | "answer"
    pub pub_ip: String,
    pub pub_port: u16,
    #[serde(default)]
    pub lan_ips: Vec<String>,
    pub ts_ms: i64,
    pub session_nonce: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NostrEvent {
    pub id: String,
    pub pubkey: String,
    pub created_at: u64,
    pub kind: u16,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    pub sig: String,
}

/// Computes the canonical NIP-01 SHA-256 event ID digest (`[0, pubkey, created_at, kind, tags, content]`).
pub fn compute_nostr_event_id_bytes(
    pubkey: &str,
    created_at: u64,
    kind: u16,
    tags: &[Vec<String>],
    content: &str,
) -> Result<[u8; 32], String> {
    let serialized = serde_json::to_string(&(0u8, pubkey, created_at, kind, tags, content))
        .map_err(|e| format!("Nostr olay serileştirme hatası: {e}"))?;
    let mut hasher = Sha256::new();
    hasher.update(serialized.as_bytes());
    Ok(hasher.finalize().into())
}

/// Signs an encrypted Nostr `kind: 25872` signaling event using an ephemeral BIP-340 Schnorr keypair.
pub fn build_signed_nostr_event(
    pair_token: &str,
    ticket: &NostrTicket,
    created_at_secs: u64,
) -> Result<NostrEvent, String> {
    let ticket_json =
        serde_json::to_vec(ticket).map_err(|e| format!("Bilet JSON hatası: {e}"))?;
    let content = encrypt_nostr_ticket(pair_token, &ticket_json)?;
    let room_tag = nostr_room_tag(pair_token);
    let tags = vec![vec!["t".to_string(), room_tag]];

    let mut sk_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut sk_bytes);
    let signing_key =
        SigningKey::from_bytes(&sk_bytes).map_err(|e| format!("k256 anahtar hatası: {e}"))?;
    let pubkey = hex::encode(signing_key.verifying_key().to_bytes());

    let id_bytes =
        compute_nostr_event_id_bytes(&pubkey, created_at_secs, NOSTR_KIND_SENKRON, &tags, &content)?;
    let mut aux_rand = [0u8; 32];
    OsRng.fill_bytes(&mut aux_rand);
    let sig = signing_key
        .sign_raw(&id_bytes, &aux_rand)
        .map_err(|e| format!("BIP-340 Schnorr imza hatası: {e}"))?;

    Ok(NostrEvent {
        id: hex::encode(id_bytes),
        pubkey,
        created_at: created_at_secs,
        kind: NOSTR_KIND_SENKRON,
        tags,
        content,
        sig: hex::encode(sig.to_bytes()),
    })
}

/// Verifies a Nostr event's NIP-01 ID hash and BIP-340 Schnorr signature.
pub fn verify_nostr_event_signature(ev: &NostrEvent) -> Result<(), String> {
    if ev.kind != NOSTR_KIND_SENKRON {
        return Err("Beklenmeyen Nostr event kind".to_string());
    }
    let id_bytes = compute_nostr_event_id_bytes(
        &ev.pubkey,
        ev.created_at,
        ev.kind,
        &ev.tags,
        &ev.content,
    )?;
    let expected_id = hex::encode(id_bytes);
    if !expected_id.eq_ignore_ascii_case(&ev.id) {
        return Err("Nostr olay ID özeti eşleşmedi".to_string());
    }
    let pk_bytes = hex::decode(&ev.pubkey).map_err(|_| "Geçersiz pubkey hex".to_string())?;
    let vk = VerifyingKey::from_bytes(&pk_bytes).map_err(|_| "Geçersiz pubkey".to_string())?;
    let sig_bytes = hex::decode(&ev.sig).map_err(|_| "Geçersiz imza hex".to_string())?;
    let sig = SchnorrSignature::try_from(sig_bytes.as_slice())
        .map_err(|_| "Geçersiz BIP-340 imza".to_string())?;
    vk.verify_raw(&id_bytes, &sig)
        .map_err(|_| "BIP-340 Schnorr imza doğrulaması başarısız".to_string())
}

/// Validates signature, decrypts ticket with `pair_token`, and enforces +/- 120s freshness.
pub fn parse_and_verify_nostr_ticket(
    ev: &NostrEvent,
    pair_token: &str,
    self_device_id: &str,
    now_ms: i64,
) -> Result<NostrTicket, String> {
    verify_nostr_event_signature(ev)?;
    let pt = decrypt_nostr_ticket(pair_token, &ev.content)?;
    let ticket: NostrTicket =
        serde_json::from_slice(&pt).map_err(|e| format!("Nostr bilet JSON hatası: {e}"))?;
    if ticket.v != 1 {
        return Err("Desteklenmeyen Nostr bilet sürümü".to_string());
    }
    if ticket.from == self_device_id {
        return Err("Kendi Nostr bileti yoksayıldı".to_string());
    }
    if (now_ms - ticket.ts_ms).abs() > NOSTR_TICKET_MAX_SKEW_MS {
        return Err("Süresi dolmuş Nostr bileti".to_string());
    }
    Ok(ticket)
}

/// Publishes a signed `kind: 25872` event to all Nostr WSS relays in parallel.
pub async fn publish_nostr_event_to_relays(ev: &NostrEvent) -> usize {
    let msg_txt = match serde_json::to_string(&serde_json::json!(["EVENT", ev])) {
        Ok(s) => s,
        Err(_) => return 0,
    };
    let mut handles = Vec::with_capacity(NOSTR_RELAYS.len());
    for relay in NOSTR_RELAYS {
        let payload = msg_txt.clone();
        handles.push(tokio::spawn(async move {
            let Ok(Ok((mut ws, _))) =
                tokio::time::timeout(Duration::from_secs(5), tokio_tungstenite::connect_async(relay))
                    .await
            else {
                return false;
            };
            if ws.send(Message::Text(payload)).await.is_err() {
                return false;
            }
            let _ = tokio::time::timeout(Duration::from_millis(900), ws.next()).await;
            let _ = ws.close(None).await;
            true
        }));
    }
    let mut ok_count = 0usize;
    for h in handles {
        if h.await.unwrap_or(false) {
            ok_count += 1;
        }
    }
    ok_count
}

#[derive(Debug, Clone)]
pub struct IncomingOffer {
    pub device_id: String,
    pub pair_token: String,
    pub ticket: NostrTicket,
}

/// Maintains persistent Nostr WSS subscriptions for paired devices (`kind: 25872`) while remote access is enabled.
pub async fn run_nostr_offer_listener(
    relay_url: &'static str,
    rooms: Arc<Mutex<Vec<(String, String)>>>, // (device_id, pair_token)
    rooms_notify: Arc<Notify>,
    self_device_id: String,
    offer_tx: mpsc::UnboundedSender<IncomingOffer>,
    stop_flag: Arc<std::sync::atomic::AtomicBool>,
) {
    while !stop_flag.load(std::sync::atomic::Ordering::Relaxed) {
        let room_snapshot = rooms.lock().await.clone();
        if room_snapshot.is_empty() {
            tokio::select! {
                _ = rooms_notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
            }
            continue;
        }

        let Ok(Ok((mut ws, _))) = tokio::time::timeout(
            Duration::from_secs(6),
            tokio_tungstenite::connect_async(relay_url),
        )
        .await
        else {
            tokio::select! {
                _ = rooms_notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(4)) => {}
            }
            continue;
        };

        let mut tag_map: HashMap<String, (String, String)> = HashMap::new();
        let mut tags = Vec::new();
        for (did, tok) in &room_snapshot {
            let rt = nostr_room_tag(tok);
            tags.push(rt.clone());
            tag_map.insert(rt, (did.clone(), tok.clone()));
        }

        let since_sec = (now_epoch_ms() / 1000).saturating_sub(120).max(0) as u64;
        let sub_id = format!("sk-{}", &self_device_id.chars().take(8).collect::<String>());
        let req = serde_json::json!([
            "REQ",
            sub_id,
            {
                "kinds": [NOSTR_KIND_SENKRON],
                "#t": tags,
                "since": since_sec
            }
        ]);
        if ws.send(Message::Text(req.to_string())).await.is_err() {
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        }

        let mut seen_events: VecDeque<String> = VecDeque::with_capacity(64);
        let mut last_room_check = Instant::now();
        let mut skip_reconnect_delay = false;

        loop {
            if stop_flag.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = ws.close(None).await;
                return;
            }
            if last_room_check.elapsed() >= Duration::from_secs(10) {
                last_room_check = Instant::now();
                let current_rooms = rooms.lock().await.clone();
                if current_rooms.len() != room_snapshot.len()
                    || current_rooms
                        .iter()
                        .zip(room_snapshot.iter())
                        .any(|(a, b)| a.0 != b.0 || a.1 != b.1)
                {
                    let _ = ws.close(None).await;
                    skip_reconnect_delay = true;
                    break;
                }
            }

            let next = tokio::select! {
                _ = rooms_notify.notified() => {
                    let _ = ws.close(None).await;
                    skip_reconnect_delay = true;
                    break;
                }
                res = tokio::time::timeout(Duration::from_secs(12), ws.next()) => res,
            };
            match next {
                Ok(Some(Ok(Message::Text(txt)))) => {
                    let Ok(arr) = serde_json::from_str::<serde_json::Value>(&txt) else {
                        continue;
                    };
                    let Some(items) = arr.as_array() else {
                        continue;
                    };
                    if items.first().and_then(|v| v.as_str()) != Some("EVENT") || items.len() < 3 {
                        continue;
                    }
                    let Ok(ev) = serde_json::from_value::<NostrEvent>(items[2].clone()) else {
                        continue;
                    };
                    if seen_events.contains(&ev.id) {
                        continue;
                    }
                    if seen_events.len() >= 64 {
                        seen_events.pop_front();
                    }
                    seen_events.push_back(ev.id.clone());

                    let event_tag = ev
                        .tags
                        .iter()
                        .find(|t| t.len() >= 2 && t[0] == "t")
                        .map(|t| t[1].as_str());
                    let Some(rt) = event_tag else {
                        continue;
                    };
                    let Some((peer_id, tok)) = tag_map.get(rt) else {
                        continue;
                    };
                    if let Ok(ticket) =
                        parse_and_verify_nostr_ticket(&ev, tok, &self_device_id, now_epoch_ms())
                    {
                        if ticket.role == "offer" {
                            let _ = offer_tx.send(IncomingOffer {
                                device_id: peer_id.clone(),
                                pair_token: tok.clone(),
                                ticket,
                            });
                        }
                    }
                }
                Ok(Some(Ok(Message::Ping(p)))) => {
                    let _ = ws.send(Message::Pong(p)).await;
                }
                Ok(Some(Ok(_))) => {}
                Ok(Some(Err(_))) | Ok(None) => break,
                Err(_) => {
                    // Keepalive ping or room refresh
                    if ws.send(Message::Ping(Vec::new())).await.is_err() {
                        break;
                    }
                }
            }
        }
        if !skip_reconnect_delay {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }
}

// ---- SKP2 UDP Framing, Fragmentation & Reassembly ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skp2Packet {
    Punch {
        session_nonce: [u8; 16],
    },
    PunchAck {
        session_nonce: [u8; 16],
    },
    Reliable {
        seq: u32,
        ack: u32,
        frag_idx: u16,
        frag_cnt: u16,
        flags: u8,
        payload: Vec<u8>,
    },
    Ack {
        ack_seq: u32,
        echo_ts_ms: u64,
    },
    MediaFrag {
        frame_id: u32,
        frag_idx: u16,
        frag_cnt: u16,
        kind: u8,
        payload: Vec<u8>,
    },
    Keepalive {
        ts_ms: u64,
    },
}

pub fn encode_skp2_packet(pkt: &Skp2Packet) -> Vec<u8> {
    match pkt {
        Skp2Packet::Punch { session_nonce } => {
            let mut out = Vec::with_capacity(21);
            out.extend_from_slice(SKP2_MAGIC);
            out.push(SKP2_MSG_PUNCH);
            out.extend_from_slice(session_nonce);
            out
        }
        Skp2Packet::PunchAck { session_nonce } => {
            let mut out = Vec::with_capacity(21);
            out.extend_from_slice(SKP2_MAGIC);
            out.push(SKP2_MSG_PUNCH_ACK);
            out.extend_from_slice(session_nonce);
            out
        }
        Skp2Packet::Reliable {
            seq,
            ack,
            frag_idx,
            frag_cnt,
            flags,
            payload,
        } => {
            let mut out = Vec::with_capacity(SKP2_RELIABLE_HEADER_LEN + payload.len());
            out.extend_from_slice(SKP2_MAGIC);
            out.push(SKP2_MSG_RELIABLE);
            out.extend_from_slice(&seq.to_be_bytes());
            out.extend_from_slice(&ack.to_be_bytes());
            out.extend_from_slice(&frag_idx.to_be_bytes());
            out.extend_from_slice(&frag_cnt.to_be_bytes());
            out.push(*flags);
            out.extend_from_slice(payload);
            out
        }
        Skp2Packet::Ack {
            ack_seq,
            echo_ts_ms,
        } => {
            let mut out = Vec::with_capacity(17);
            out.extend_from_slice(SKP2_MAGIC);
            out.push(SKP2_MSG_ACK);
            out.extend_from_slice(&ack_seq.to_be_bytes());
            out.extend_from_slice(&echo_ts_ms.to_be_bytes());
            out
        }
        Skp2Packet::MediaFrag {
            frame_id,
            frag_idx,
            frag_cnt,
            kind,
            payload,
        } => {
            let mut out = Vec::with_capacity(SKP2_MEDIA_HEADER_LEN + payload.len());
            out.extend_from_slice(SKP2_MAGIC);
            out.push(SKP2_MSG_MEDIA_FRAG);
            out.extend_from_slice(&frame_id.to_be_bytes());
            out.extend_from_slice(&frag_idx.to_be_bytes());
            out.extend_from_slice(&frag_cnt.to_be_bytes());
            out.push(*kind);
            out.extend_from_slice(payload);
            out
        }
        Skp2Packet::Keepalive { ts_ms } => {
            let mut out = Vec::with_capacity(13);
            out.extend_from_slice(SKP2_MAGIC);
            out.push(SKP2_MSG_KEEPALIVE);
            out.extend_from_slice(&ts_ms.to_be_bytes());
            out
        }
    }
}

pub fn decode_skp2_packet(raw: &[u8]) -> Result<Skp2Packet, String> {
    if raw.len() < 5 || &raw[0..4] != SKP2_MAGIC {
        return Err("Geçersiz SKP2 paketi".to_string());
    }
    match raw[4] {
        SKP2_MSG_PUNCH | SKP2_MSG_PUNCH_ACK => {
            if raw.len() < 21 {
                return Err("SKP2 PUNCH paketi kısa".to_string());
            }
            let mut nonce = [0u8; 16];
            nonce.copy_from_slice(&raw[5..21]);
            if raw[4] == SKP2_MSG_PUNCH {
                Ok(Skp2Packet::Punch {
                    session_nonce: nonce,
                })
            } else {
                Ok(Skp2Packet::PunchAck {
                    session_nonce: nonce,
                })
            }
        }
        SKP2_MSG_RELIABLE => {
            if raw.len() < SKP2_RELIABLE_HEADER_LEN {
                return Err("SKP2 RELIABLE başlığı kısa".to_string());
            }
            let seq = u32::from_be_bytes([raw[5], raw[6], raw[7], raw[8]]);
            let ack = u32::from_be_bytes([raw[9], raw[10], raw[11], raw[12]]);
            let frag_idx = u16::from_be_bytes([raw[13], raw[14]]);
            let frag_cnt = u16::from_be_bytes([raw[15], raw[16]]);
            let flags = raw[17];
            Ok(Skp2Packet::Reliable {
                seq,
                ack,
                frag_idx,
                frag_cnt,
                flags,
                payload: raw[SKP2_RELIABLE_HEADER_LEN..].to_vec(),
            })
        }
        SKP2_MSG_ACK => {
            if raw.len() < 17 {
                return Err("SKP2 ACK başlığı kısa".to_string());
            }
            let ack_seq = u32::from_be_bytes([raw[5], raw[6], raw[7], raw[8]]);
            let mut ts = [0u8; 8];
            ts.copy_from_slice(&raw[9..17]);
            Ok(Skp2Packet::Ack {
                ack_seq,
                echo_ts_ms: u64::from_be_bytes(ts),
            })
        }
        SKP2_MSG_MEDIA_FRAG => {
            if raw.len() < SKP2_MEDIA_HEADER_LEN {
                return Err("SKP2 MEDIA_FRAG başlığı kısa".to_string());
            }
            let frame_id = u32::from_be_bytes([raw[5], raw[6], raw[7], raw[8]]);
            let frag_idx = u16::from_be_bytes([raw[9], raw[10]]);
            let frag_cnt = u16::from_be_bytes([raw[11], raw[12]]);
            let kind = raw[13];
            Ok(Skp2Packet::MediaFrag {
                frame_id,
                frag_idx,
                frag_cnt,
                kind,
                payload: raw[SKP2_MEDIA_HEADER_LEN..].to_vec(),
            })
        }
        SKP2_MSG_KEEPALIVE => {
            if raw.len() < 13 {
                return Err("SKP2 KEEPALIVE başlığı kısa".to_string());
            }
            let mut ts = [0u8; 8];
            ts.copy_from_slice(&raw[5..13]);
            Ok(Skp2Packet::Keepalive {
                ts_ms: u64::from_be_bytes(ts),
            })
        }
        other => Err(format!("Bilinmeyen SKP2 mesaj tipi: 0x{other:02x}")),
    }
}

/// Splits a `SKEN`-wrapped reliable payload into MTU-safe (`<= 1200 B`) `SKP2 RELIABLE` packets.
pub fn fragment_reliable_message(
    sken_bytes: &[u8],
    next_seq: &mut u32,
    ack: u32,
) -> Result<Vec<Skp2Packet>, String> {
    if sken_bytes.is_empty() {
        return Err("Boş güvenilir mesaj parçalanamaz".to_string());
    }
    let chunks: Vec<&[u8]> = sken_bytes.chunks(SKP2_RELIABLE_MAX_CHUNK).collect();
    if chunks.len() > u16::MAX as usize {
        return Err("Güvenilir mesaj parça sayısı u16 sınırını aşıyor".to_string());
    }
    let frag_cnt = chunks.len() as u16;
    let mut pkts = Vec::with_capacity(chunks.len());
    for (idx, chunk) in chunks.into_iter().enumerate() {
        let seq = *next_seq;
        *next_seq = next_seq.wrapping_add(1).max(1);
        pkts.push(Skp2Packet::Reliable {
            seq,
            ack,
            frag_idx: idx as u16,
            frag_cnt,
            flags: if idx + 1 == frag_cnt as usize { 1 } else { 0 },
            payload: chunk.to_vec(),
        });
    }
    Ok(pkts)
}

/// Splits a `SKEN`-wrapped media payload into MTU-safe (`<= 1200 B`) `SKP2 MEDIA_FRAG` packets.
pub fn fragment_media_frame(
    frame_id: u32,
    kind: u8,
    sken_bytes: &[u8],
) -> Result<Vec<Skp2Packet>, String> {
    if sken_bytes.is_empty() {
        return Err("Boş medya karesi parçalanamaz".to_string());
    }
    let chunks: Vec<&[u8]> = sken_bytes.chunks(SKP2_MEDIA_MAX_CHUNK).collect();
    if chunks.len() > u16::MAX as usize {
        return Err("Medya karesi parça sayısı u16 sınırını aşıyor".to_string());
    }
    let frag_cnt = chunks.len() as u16;
    Ok(chunks
        .into_iter()
        .enumerate()
        .map(|(idx, chunk)| Skp2Packet::MediaFrag {
            frame_id,
            frag_idx: idx as u16,
            frag_cnt,
            kind,
            payload: chunk.to_vec(),
        })
        .collect())
}

struct ReliableMsgSlot {
    frag_cnt: u16,
    parts: BTreeMap<u16, Vec<u8>>,
    created_at: Instant,
}

/// Reassembles fragmented `0x03 RELIABLE` packets while deduplicating already-delivered messages.
pub struct ReliableReassembler {
    pending: BTreeMap<u32, ReliableMsgSlot>,
    delivered: VecDeque<u32>,
    highest_contiguous: u32,
    received_seqs: BTreeSet<u32>,
}

impl Default for ReliableReassembler {
    fn default() -> Self {
        Self::new()
    }
}

impl ReliableReassembler {
    pub fn new() -> Self {
        Self {
            pending: BTreeMap::new(),
            delivered: VecDeque::with_capacity(256),
            highest_contiguous: 0,
            received_seqs: BTreeSet::new(),
        }
    }

    pub fn mark_seq_received(&mut self, seq: u32) {
        if seq > self.highest_contiguous {
            self.received_seqs.insert(seq);
            while self.received_seqs.len() > 512 {
                if let Some(&oldest) = self.received_seqs.iter().next() {
                    self.received_seqs.remove(&oldest);
                } else {
                    break;
                }
            }
            while self
                .received_seqs
                .remove(&(self.highest_contiguous.wrapping_add(1)))
            {
                self.highest_contiguous = self.highest_contiguous.wrapping_add(1);
            }
        }
    }

    pub fn highest_contiguous_seq(&self) -> u32 {
        self.highest_contiguous
    }

    pub fn push(
        &mut self,
        seq: u32,
        frag_idx: u16,
        frag_cnt: u16,
        payload: Vec<u8>,
    ) -> Option<Vec<u8>> {
        if frag_cnt == 0 || frag_cnt > 512 || frag_idx >= frag_cnt {
            return None;
        }
        let base_seq = seq.saturating_sub(frag_idx as u32);
        if self.delivered.contains(&base_seq) {
            return None;
        }

        if frag_cnt == 1 {
            self.mark_delivered(base_seq);
            return Some(payload);
        }

        if self.pending.len() >= 64 && !self.pending.contains_key(&base_seq) {
            let now = Instant::now();
            self.pending
                .retain(|_, v| now.duration_since(v.created_at) < Duration::from_secs(15));
            while self.pending.len() >= 64 {
                if let Some(&oldest_seq) = self.pending.keys().next() {
                    self.pending.remove(&oldest_seq);
                } else {
                    break;
                }
            }
        }

        let slot = self.pending.entry(base_seq).or_insert_with(|| ReliableMsgSlot {
            frag_cnt,
            parts: BTreeMap::new(),
            created_at: Instant::now(),
        });
        if slot.frag_cnt != frag_cnt {
            return None;
        }
        slot.parts.insert(frag_idx, payload);
        if slot.parts.len() == frag_cnt as usize {
            let completed = self.pending.remove(&base_seq)?;
            let total_len: usize = completed.parts.values().map(|v| v.len()).sum();
            let mut full = Vec::with_capacity(total_len);
            for (_, part) in completed.parts {
                full.extend_from_slice(&part);
            }
            self.mark_delivered(base_seq);
            Some(full)
        } else {
            None
        }
    }

    fn mark_delivered(&mut self, base_seq: u32) {
        if self.delivered.len() >= 256 {
            self.delivered.pop_front();
        }
        self.delivered.push_back(base_seq);
    }
}

struct MediaFrameSlot {
    frag_cnt: u16,
    kind: u8,
    parts: BTreeMap<u16, Vec<u8>>,
    created_at: Instant,
}

/// Low-latency `0x05 MEDIA_FRAG` reassembler: drops incomplete frames on expiry/eviction and reports video loss.
pub struct MediaReassembler {
    pending: BTreeMap<u32, MediaFrameSlot>,
    last_completed_id: u32,
}

impl Default for MediaReassembler {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaReassembler {
    pub fn new() -> Self {
        Self {
            pending: BTreeMap::new(),
            last_completed_id: 0,
        }
    }

    /// Inserts a fragment. Returns `(Option<completed_sken_bytes>, video_frame_lost)`.
    pub fn push(
        &mut self,
        frame_id: u32,
        frag_idx: u16,
        frag_cnt: u16,
        kind: u8,
        payload: Vec<u8>,
    ) -> (Option<(u8, Vec<u8>)>, bool) {
        if frag_cnt == 0 || frag_idx >= frag_cnt {
            return (None, false);
        }
        if frame_id <= self.last_completed_id && self.last_completed_id - frame_id < 10_000 {
            return (None, false);
        }

        let mut video_lost = false;
        let now = Instant::now();
        // Drop stale incomplete frames older than 120 ms or > 4 frames behind
        let stale_ids: Vec<u32> = self
            .pending
            .iter()
            .filter(|(&fid, slot)| {
                (fid < frame_id && frame_id - fid > 3)
                    || now.duration_since(slot.created_at) > Duration::from_millis(120)
            })
            .map(|(&fid, _)| fid)
            .collect();
        for sid in stale_ids {
            if let Some(dropped) = self.pending.remove(&sid) {
                if dropped.kind == SKP2_MEDIA_KIND_SKSC {
                    video_lost = true;
                }
            }
        }

        if frag_cnt == 1 {
            self.last_completed_id = self.last_completed_id.max(frame_id);
            return (Some((kind, payload)), video_lost);
        }

        let slot = self.pending.entry(frame_id).or_insert_with(|| MediaFrameSlot {
            frag_cnt,
            kind,
            parts: BTreeMap::new(),
            created_at: now,
        });
        if slot.frag_cnt != frag_cnt || slot.kind != kind {
            return (None, video_lost);
        }
        slot.parts.insert(frag_idx, payload);
        if slot.parts.len() == frag_cnt as usize {
            if let Some(completed) = self.pending.remove(&frame_id) {
                let total: usize = completed.parts.values().map(|v| v.len()).sum();
                let mut out = Vec::with_capacity(total);
                for (_, p) in completed.parts {
                    out.extend_from_slice(&p);
                }
                self.last_completed_id = self.last_completed_id.max(frame_id);
                return (Some((completed.kind, out)), video_lost);
            }
        }
        (None, video_lost)
    }
}

/// Builds candidate UDP punch endpoints (public IP:port +/- 2 ports + LAN IPs at `pub_port`).
pub fn build_punch_targets(ticket: &NostrTicket) -> Vec<SocketAddr> {
    let mut targets = Vec::new();
    if let Ok(ip) = ticket.pub_ip.parse::<IpAddr>() {
        if ticket.pub_port > 0 {
            targets.push(SocketAddr::new(ip, ticket.pub_port));
            for delta in [1u16, 2u16] {
                if let Some(p) = ticket.pub_port.checked_add(delta) {
                    targets.push(SocketAddr::new(ip, p));
                }
                if let Some(p) = ticket.pub_port.checked_sub(delta) {
                    if p > 0 {
                        targets.push(SocketAddr::new(ip, p));
                    }
                }
            }
        }
    }
    if ticket.pub_port > 0 {
        for lan in &ticket.lan_ips {
            if let Ok(ip) = lan.parse::<IpAddr>() {
                let addr = SocketAddr::new(ip, ticket.pub_port);
                if !targets.contains(&addr) {
                    targets.push(addr);
                }
            }
        }
    }
    targets
}

/// Performs simultaneous UDP hole punching on `udp` using `session_nonce` (150 ms cadence, up to 10s).
/// Returns the peer's punched socket address along with any early `Skp2Packet::Reliable` received during punch.
pub async fn punch_udp_peer(
    udp: &UdpSocket,
    targets: &[SocketAddr],
    session_nonce: [u8; 16],
    timeout: Duration,
) -> Result<(SocketAddr, Option<Skp2Packet>), String> {
    if targets.is_empty() {
        return Err("P2P hedef adresi yok".to_string());
    }
    let punch_pkt = encode_skp2_packet(&Skp2Packet::Punch { session_nonce });
    let punch_ack_pkt = encode_skp2_packet(&Skp2Packet::PunchAck { session_nonce });
    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 2048];
    let mut acked_peer: Option<SocketAddr> = None;

    while Instant::now() < deadline {
        for &tgt in targets {
            let _ = udp.send_to(&punch_pkt, tgt).await;
        }
        let step_end = (Instant::now() + Duration::from_millis(150)).min(deadline);
        while Instant::now() < step_end {
            let rem = step_end.saturating_duration_since(Instant::now());
            let Ok(Ok((len, src))) = tokio::time::timeout(rem, udp.recv_from(&mut buf)).await
            else {
                break;
            };
            if let Ok(pkt) = decode_skp2_packet(&buf[..len]) {
                match pkt {
                    Skp2Packet::Punch {
                        session_nonce: rx_n,
                    } if rx_n == session_nonce => {
                        let _ = udp.send_to(&punch_ack_pkt, src).await;
                        acked_peer = Some(src);
                    }
                    Skp2Packet::PunchAck {
                        session_nonce: rx_n,
                    } if rx_n == session_nonce => {
                        let _ = udp.send_to(&punch_ack_pkt, src).await;
                        return Ok((src, None));
                    }
                    Skp2Packet::Reliable { .. } if targets.iter().any(|t| t.ip() == src.ip()) => {
                        let _ = udp.send_to(&punch_ack_pkt, src).await;
                        return Ok((src, Some(pkt)));
                    }
                    _ => {}
                }
            }
        }
        if let Some(peer) = acked_peer {
            // Send one extra PUNCH_ACK burst then enter active session
            for _ in 0..2 {
                let _ = udp.send_to(&punch_ack_pkt, peer).await;
            }
            return Ok((peer, None));
        }
    }

    Err("P2P UDP delme zaman aşımına uğradı (10 sn)".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stun_xor_mapped_address_parse_and_suitability_classification() {
        let tx_id: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let req = build_stun_binding_request(&tx_id);
        assert_eq!(&req[0..2], &[0x00, 0x01]);
        assert_eq!(&req[4..8], &STUN_MAGIC_COOKIE.to_be_bytes());
        assert_eq!(&req[8..20], &tx_id);

        // Craft STUN Binding Success Response with XOR-MAPPED-ADDRESS for 203.0.113.42:54321
        let public_ip = Ipv4Addr::new(203, 0, 113, 42);
        let public_port: u16 = 54321;
        let xport = public_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
        let xip = u32::from(public_ip) ^ STUN_MAGIC_COOKIE;

        let mut resp = Vec::new();
        resp.extend_from_slice(&STUN_BINDING_RESPONSE.to_be_bytes());
        resp.extend_from_slice(&12u16.to_be_bytes()); // attr hdr 4B + val 8B
        resp.extend_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        resp.extend_from_slice(&tx_id);
        resp.extend_from_slice(&STUN_ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
        resp.extend_from_slice(&8u16.to_be_bytes());
        resp.push(0x00);
        resp.push(0x01); // IPv4
        resp.extend_from_slice(&xport.to_be_bytes());
        resp.extend_from_slice(&xip.to_be_bytes());

        let parsed = parse_stun_binding_response(&resp, &tx_id).expect("parse stun");
        assert_eq!(parsed, SocketAddr::new(IpAddr::V4(public_ip), public_port));

        // Classification checks
        let cone = classify_stun_mappings(&[
            StunMapping {
                server: "s1".into(),
                mapped_addr: parsed,
                rtt_ms: 14,
            },
            StunMapping {
                server: "s2".into(),
                mapped_addr: parsed,
                rtt_ms: 22,
            },
        ]);
        assert_eq!(cone.status, SuitabilityStatus::DirectReady);

        let symmetric = classify_stun_mappings(&[
            StunMapping {
                server: "s1".into(),
                mapped_addr: parsed,
                rtt_ms: 15,
            },
            StunMapping {
                server: "s2".into(),
                mapped_addr: SocketAddr::new(IpAddr::V4(public_ip), 54399),
                rtt_ms: 25,
            },
        ]);
        assert_eq!(symmetric.status, SuitabilityStatus::Restricted);

        let blocked = classify_stun_mappings(&[]);
        assert_eq!(blocked.status, SuitabilityStatus::Blocked);
    }

    #[test]
    fn skp2_fragmentation_and_reassembly_mtu_and_loss() {
        let big_payload = vec![0xABu8; 4000];
        let mut seq = 1u32;
        let pkts = fragment_reliable_message(&big_payload, &mut seq, 0).expect("frag reliable");
        assert!(pkts.len() >= 4);
        for p in &pkts {
            let wire = encode_skp2_packet(p);
            assert!(wire.len() <= SKP2_MTU);
            let dec = decode_skp2_packet(&wire).expect("decode wire");
            assert_eq!(&dec, p);
        }

        // Reassemble out-of-order
        let mut reasm = ReliableReassembler::new();
        let mut out = None;
        for p in pkts.into_iter().rev() {
            if let Skp2Packet::Reliable {
                seq,
                frag_idx,
                frag_cnt,
                payload,
                ..
            } = p
            {
                if let Some(full) = reasm.push(seq, frag_idx, frag_cnt, payload) {
                    out = Some(full);
                }
            }
        }
        assert_eq!(out.as_deref(), Some(big_payload.as_slice()));

        // Media frag reassembly + missing video frame triggers keyframe flag
        let media_pkts = fragment_media_frame(1, SKP2_MEDIA_KIND_SKSC, &big_payload).unwrap();
        let mut m_reasm = MediaReassembler::new();
        // Deliver only frag 0 of frame 1 (incomplete)
        if let Skp2Packet::MediaFrag {
            frame_id,
            frag_idx,
            frag_cnt,
            kind,
            payload,
        } = &media_pkts[0]
        {
            let (done, lost) = m_reasm.push(*frame_id, *frag_idx, *frag_cnt, *kind, payload.clone());
            assert!(done.is_none());
            assert!(!lost);
        }
        // Jump to frame 5 -> frame 1 evicted -> video_lost == true
        let f5 = fragment_media_frame(5, SKP2_MEDIA_KIND_SKSC, b"SKEN-small").unwrap();
        if let Skp2Packet::MediaFrag {
            frame_id,
            frag_idx,
            frag_cnt,
            kind,
            payload,
        } = &f5[0]
        {
            let (done, lost) = m_reasm.push(*frame_id, *frag_idx, *frag_cnt, *kind, payload.clone());
            assert_eq!(done, Some((SKP2_MEDIA_KIND_SKSC, b"SKEN-small".to_vec())));
            assert!(lost);
        }
    }

    #[test]
    fn nostr_bip340_event_signature_and_ticket_roundtrip() {
        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let now = now_epoch_ms();
        let ticket = NostrTicket {
            v: 1,
            from: "android-peer".to_string(),
            role: "offer".to_string(),
            pub_ip: "198.51.100.10".to_string(),
            pub_port: 49152,
            lan_ips: vec!["192.168.1.45".to_string()],
            ts_ms: now,
            session_nonce: "00112233445566778899aabbccddeeff".to_string(),
        };
        let mut ev = build_signed_nostr_event(token, &ticket, (now / 1000) as u64)
            .expect("build signed event");
        assert_eq!(ev.kind, NOSTR_KIND_SENKRON);
        assert_eq!(ev.pubkey.len(), 64);
        assert_eq!(ev.sig.len(), 128);
        assert_eq!(ev.id.len(), 64);

        let parsed = parse_and_verify_nostr_ticket(&ev, token, "pc-self", now)
            .expect("verify & decrypt ticket");
        assert_eq!(parsed, ticket);

        // Tampering content breaks signature/id verification
        ev.content.push('A');
        assert!(parse_and_verify_nostr_ticket(&ev, token, "pc-self", now).is_err());
    }

    #[test]
    fn reliable_reassembler_contiguous_ack_waits_for_missing_seq1() {
        let mut reasm = ReliableReassembler::new();
        assert_eq!(reasm.highest_contiguous_seq(), 0);
        reasm.mark_seq_received(2);
        assert_eq!(reasm.highest_contiguous_seq(), 0);
        reasm.mark_seq_received(1);
        assert_eq!(reasm.highest_contiguous_seq(), 2);
        reasm.mark_seq_received(3);
        assert_eq!(reasm.highest_contiguous_seq(), 3);
    }

    #[tokio::test]
    async fn punch_udp_peer_preserves_early_reliable_packet() {
        let a = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let b = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let b_addr = b.local_addr().unwrap();
        let nonce = [7u8; 16];

        let early = Skp2Packet::Reliable {
            seq: 1,
            ack: 0,
            frag_idx: 0,
            frag_cnt: 1,
            flags: 0,
            payload: br#"{"type":"hello"}"#.to_vec(),
        };
        let early_wire = encode_skp2_packet(&early);

        let peer_task = tokio::spawn(async move {
            let mut buf = [0u8; 256];
            let (_len, src) = b.recv_from(&mut buf).await.unwrap();
            b.send_to(&early_wire, src).await.unwrap();
        });

        let (punched_addr, first_pkt) =
            punch_udp_peer(&a, &[b_addr], nonce, Duration::from_secs(2))
                .await
                .expect("punch succeeds on early reliable");
        assert_eq!(punched_addr, b_addr);
        assert_eq!(first_pkt, Some(early));
        let _ = peer_task.await;
    }
}
