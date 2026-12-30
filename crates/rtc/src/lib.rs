//! One connection between host and helper. Starts with an encrypted data
//! channel only. The place for the picture is agreed from the beginning, but it
//! stays empty until the host releases it.
use anyhow::{Context, Result, ensure};
pub use libwebrtc;
use libwebrtc::MediaType;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::prelude::*;
use libwebrtc::stats::{DtlsTransportState, IceCandidateType, RtcStats};
use libwebrtc::video_source::native::NativeVideoSource;
use libwebrtc::video_track::RtcVideoTrack;
use tokio::sync::{mpsc, watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Shows its screen and decides.
    Host,
    Helper,
}
#[derive(Clone, Default)]
pub struct Ways {
    pub servers: Vec<IceServer>,
    /// The other side does not learn our address.
    pub relay_only: bool,
}
/// What goes to the other side through the broker.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub mid: String,
    pub line: i32,
    pub text: String,
}
/// SHA-256 of the certificates that were really used in the handshake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identities {
    pub host: String,
    pub helper: String,
}
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    pub relayed: bool,
    pub tls_version: String,
    /// Includes padding, which measures the bandwidth and shows nothing.
    pub video_packets: u64,
    /// Content of the picture in bytes, without padding and repetitions.
    pub video_bytes: u64,
    pub frames: u32,
    pub coder: String,
}
pub struct Peer {
    role: Role,
    factory: PeerConnectionFactory,
    pc: PeerConnection,
    channel: DataChannel,
    picture: Option<RtpTransceiver>,
    state: watch::Receiver<PeerConnectionState>,
    pub candidates: mpsc::UnboundedReceiver<Candidate>,
    pub messages: mpsc::Receiver<Vec<u8>>,
    pub track: watch::Receiver<Option<RtcVideoTrack>>,
}
impl Drop for Peer {
    fn drop(&mut self) {
        self.pc.close()
    }
}
/// Longer messages do not exist in our protocol.
const LARGEST_MESSAGE: usize = 4096;
impl Peer {
    pub fn new(role: Role, ways: Ways) -> Result<Self> {
        // Every peer connection makes its own, fresh certificate.
        let factory = PeerConnectionFactory::default();
        let mut config = RtcConfiguration::default();
        config.ice_servers = ways.servers;
        config.ice_transport_type = if ways.relay_only {
            IceTransportsType::Relay
        } else {
            IceTransportsType::All
        };
        let pc = factory.create_peer_connection(config)?;
        let (set_state, state) = watch::channel(PeerConnectionState::New);
        pc.on_connection_state_change(Some(Box::new(move |s| {
            set_state.send_replace(s);
        })));
        let (found, candidates) = mpsc::unbounded_channel();
        pc.on_ice_candidate(Some(Box::new(move |c| {
            let _ = found.send(Candidate {
                mid: c.sdp_mid(),
                line: c.sdp_mline_index(),
                text: c.candidate(),
            });
        })));
        let (set_track, track) = watch::channel(None);
        pc.on_track(Some(Box::new(move |e| {
            if let MediaStreamTrack::Video(t) = e.track {
                set_track.send_replace(Some(t));
            }
        })));
        // Agreed on both sides, so nobody can open further channels to us.
        let init = DataChannelInit {
            negotiated: true,
            id: 0,
            protocol: "wyrmveil/0".into(),
            ..Default::default()
        };
        let channel = pc.create_data_channel("rechte", init)?;
        let (put, messages) = mpsc::channel(256);
        channel.on_message(Some(Box::new(move |m| {
            // A flood is dropped instead of filling the memory.
            if m.data.len() <= LARGEST_MESSAGE {
                let _ = put.try_send(m.data.to_vec());
            }
        })));
        let picture = match role {
            Role::Host => Some(pc.add_transceiver_for_media(
                MediaType::Video,
                RtpTransceiverInit {
                    direction: RtpTransceiverDirection::SendOnly,
                    stream_ids: vec!["bild".into()],
                    send_encodings: vec![],
                },
            )?),
            Role::Helper => None,
        };
        Ok(Self {
            role,
            factory,
            pc,
            channel,
            picture,
            state,
            candidates,
            messages,
            track,
        })
    }
    /// The host always begins.
    pub async fn offer(&self) -> Result<String> {
        ensure!(self.role == Role::Host, "Nur der Gastgeber beginnt");
        let options = OfferOptions {
            ice_restart: false,
            offer_to_receive_audio: None,
            offer_to_receive_video: None,
        };
        let sdp = self.pc.create_offer(options).await?;
        self.pc.set_local_description(sdp.clone()).await?;
        Ok(sdp.to_string())
    }
    pub async fn answer(&self, offer: &str) -> Result<String> {
        ensure!(self.role == Role::Helper, "Nur der Helfer antwortet");
        let offer = SessionDescription::parse(offer, SdpType::Offer)?;
        self.pc.set_remote_description(offer).await?;
        let sdp = self.pc.create_answer(AnswerOptions::default()).await?;
        self.pc.set_local_description(sdp.clone()).await?;
        Ok(sdp.to_string())
    }
    pub async fn accept(&self, answer: &str) -> Result<()> {
        let answer = SessionDescription::parse(answer, SdpType::Answer)?;
        Ok(self.pc.set_remote_description(answer).await?)
    }
    pub async fn add(&self, c: &Candidate) -> Result<()> {
        let c = IceCandidate::parse(&c.mid, c.line, &c.text)?;
        Ok(self.pc.add_ice_candidate(c).await?)
    }
    /// Waits for the encrypted connection and the channel in it.
    pub async fn connected(&self) -> Result<()> {
        let mut state = self.state.clone();
        let s = *state
            .wait_for(|s| {
                !matches!(
                    s,
                    PeerConnectionState::New | PeerConnectionState::Connecting
                )
            })
            .await?;
        ensure!(s == PeerConnectionState::Connected, "Keine Verbindung");
        while !self.is_connected()? {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await
        }
        Ok(())
    }
    /// The channel opens a moment after the encryption stands. What is sent in
    /// between is lost.
    pub fn is_connected(&self) -> Result<bool> {
        let s = *self.state.borrow();
        ensure!(
            !matches!(s, PeerConnectionState::Failed | PeerConnectionState::Closed),
            "Keine Verbindung"
        );
        Ok(s == PeerConnectionState::Connected && self.channel.state() == DataChannelState::Open)
    }
    /// Read from the finished handshake, not from what the broker passed on.
    pub async fn identities(&self) -> Result<Identities> {
        let all = self.pc.get_stats().await?;
        let transport = all
            .iter()
            .find_map(|s| match s {
                RtcStats::Transport(t) => Some(&t.transport),
                _ => None,
            })
            .context("Kein Transport")?;
        ensure!(
            transport.dtls_state == Some(DtlsTransportState::Connected),
            "Verschlüsselung steht noch nicht"
        );
        let find = |id: &str| {
            all.iter()
                .find_map(|s| match s {
                    RtcStats::Certificate(c) if c.rtc.id == id => Some(&c.certificate),
                    _ => None,
                })
                .filter(|c| c.fingerprint_algorithm == "sha-256" && c.fingerprint.len() == 95)
                .map(|c| c.fingerprint.clone())
                .context("Kein Zertifikat")
        };
        let own = find(&transport.local_certificate_id)?;
        let other = find(&transport.remote_certificate_id)?;
        ensure!(own != other, "Gegenstelle spiegelt uns selbst");
        Ok(match self.role {
            Role::Host => Identities {
                host: own,
                helper: other,
            },
            Role::Helper => Identities {
                host: other,
                helper: own,
            },
        })
    }
    pub fn send(&self, message: &[u8]) -> Result<()> {
        ensure!(message.len() <= LARGEST_MESSAGE, "Nachricht zu lang");
        Ok(self.channel.send(message, true)?)
    }
    /// From here on the helper sees something.
    pub fn show(&self, source: NativeVideoSource) -> Result<()> {
        let place = self.picture.as_ref().context("Nur der Gastgeber zeigt")?;
        let track = self.factory.create_video_track("bild", source);
        place
            .sender()
            .set_track(Some(MediaStreamTrack::Video(track)))?;
        Ok(())
    }
    pub fn hide(&self) -> Result<()> {
        let place = self.picture.as_ref().context("Nur der Gastgeber zeigt")?;
        // set_track(None) crashes in libwebrtc 0.5.2. This empties the place as
        // well, and without a new agreement it can be filled again.
        Ok(self.pc.remove_track(place.sender())?)
    }
    pub async fn numbers(&self) -> Result<Numbers> {
        let all = self.pc.get_stats().await?;
        let mut n = Numbers::default();
        let mut pair = String::new();
        for s in &all {
            match s {
                RtcStats::Transport(t) => {
                    pair = t.transport.selected_candidate_pair_id.clone();
                    n.tls_version = t.transport.tls_version.clone();
                }
                RtcStats::InboundRtp(r) => {
                    n.video_packets += r.received.packets_received;
                    n.video_bytes +=
                        r.inbound.bytes_received - r.inbound.retransmitted_bytes_received;
                    n.frames += r.inbound.frames_decoded;
                }
                RtcStats::OutboundRtp(r) => {
                    n.video_packets += r.sent.packets_sent;
                    n.video_bytes += r.sent.bytes_sent - r.outbound.retransmitted_bytes_sent;
                    n.coder = r.outbound.encoder_implementation.clone();
                }
                _ => (),
            }
        }
        let local = all.iter().find_map(|s| match s {
            RtcStats::CandidatePair(p) if p.rtc.id == pair => {
                Some(p.candidate_pair.local_candidate_id.clone())
            }
            _ => None,
        });
        n.relayed = all.iter().any(|s| {
            matches!(s, RtcStats::LocalCandidate(c) if Some(&c.rtc.id) == local.as_ref()
                && c.local_candidate.candidate_type == Some(IceCandidateType::Relay))
        });
        Ok(n)
    }
}
