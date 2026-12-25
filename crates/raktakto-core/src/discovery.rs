use crate::config::{DeviceOs, MDNS_SERVICE_TYPE};
use crate::error::Result;
use crate::preview::get_local_lan_ips;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

#[derive(Debug, Clone)]
pub struct DiscoveredPeer {
    pub device_id: String,
    pub name: String,
    pub os: DeviceOs,
    pub fingerprint_prefix: String,
    pub address: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UdpBeaconPacket {
    magic: String,
    v: u8,
    id: String,
    name: String,
    os: DeviceOs,
    fp: String,
    port: u16,
}

const BEACON_MAGIC: &str = "RAKTAKTO_DROP_V1";

pub struct DiscoveryService {
    mdns: Option<ServiceDaemon>,
    service_fullname: Option<String>,
}

impl DiscoveryService {
    /// Start mDNS service advertisement & browsing plus UDP LAN broadcast fallback.
    pub fn start(
        device_id: String,
        device_name: Arc<RwLock<String>>,
        os: DeviceOs,
        fingerprint: String,
        quic_port: u16,
        beacon_port: u16,
        enable_mdns: bool,
        enable_udp_beacon: bool,
        tx: mpsc::UnboundedSender<DiscoveredPeer>,
        shutdown: CancellationToken,
    ) -> Result<Self> {
        let fp_prefix: String = fingerprint.chars().take(16).collect();
        let mut mdns_daemon = None;
        let mut service_fullname = None;

        if enable_mdns {
            match ServiceDaemon::new() {
                Ok(daemon) => {
                    let local_name = device_name.read().unwrap().clone();
                    let ips = get_local_lan_ips();
                    let ip_addrs: Vec<IpAddr> = ips
                        .iter()
                        .filter_map(|s| s.parse::<IpAddr>().ok())
                        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
                        .collect();
                    let instance_name = format!("raktakto-{}", &device_id[..8.min(device_id.len())]);
                    let host_name = format!("{instance_name}.local.");

                    let mut props = HashMap::new();
                    props.insert("id".to_string(), device_id.clone());
                    props.insert("name".to_string(), local_name);
                    props.insert("os".to_string(), os.as_str().to_string());
                    props.insert("fp".to_string(), fp_prefix.clone());
                    props.insert("v".to_string(), "1".to_string());

                    if let Ok(info) = ServiceInfo::new(
                        MDNS_SERVICE_TYPE,
                        &instance_name,
                        &host_name,
                        ip_addrs.as_slice(),
                        quic_port,
                        Some(props),
                    ) {
                        service_fullname = Some(info.get_fullname().to_string());
                        if let Err(e) = daemon.register(info) {
                            warn!("mDNS register failed (UDP beacon fallback active): {e}");
                        } else {
                            info!("mDNS advertised {instance_name} on port {quic_port}");
                        }
                    }

                    if let Ok(receiver) = daemon.browse(MDNS_SERVICE_TYPE) {
                        let own_id = device_id.clone();
                        let tx_mdns = tx.clone();
                        let cancel = shutdown.clone();
                        tokio::task::spawn_blocking(move || {
                            while !cancel.is_cancelled() {
                                match receiver.recv_timeout(Duration::from_millis(500)) {
                                    Ok(ServiceEvent::ServiceResolved(info)) => {
                                        let props = info.get_properties();
                                        let Some(peer_id) = props.get_property_val_str("id") else {
                                            continue;
                                        };
                                        if peer_id == own_id {
                                            continue;
                                        }
                                        let name = props
                                            .get_property_val_str("name")
                                            .unwrap_or("Raktakto Device")
                                            .to_string();
                                        let peer_os = props
                                            .get_property_val_str("os")
                                            .map(DeviceOs::from_str_loose)
                                            .unwrap_or(DeviceOs::Unknown);
                                        let fp = props
                                            .get_property_val_str("fp")
                                            .unwrap_or("")
                                            .to_string();
                                        let port = info.get_port();

                                        // Prefer non-loopback IPv4 LAN address (never advertise/accept 127.0.0.1 from remote peers)
                                        let chosen_addr = info
                                            .get_addresses_v4()
                                            .into_iter()
                                            .find(|ip| !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local())
                                            .map(|ip| ip.to_string())
                                            .or_else(|| {
                                                info.get_addresses()
                                                    .iter()
                                                    .find(|ip| !ip.is_loopback() && !ip.is_unspecified())
                                                    .map(|ip| ip.to_string())
                                            });

                                        if let Some(address) = chosen_addr {
                                            let _ = tx_mdns.send(DiscoveredPeer {
                                                device_id: peer_id.to_string(),
                                                name,
                                                os: peer_os,
                                                fingerprint_prefix: fp,
                                                address,
                                                port,
                                            });
                                        }
                                    }
                                    Ok(_) => {}
                                    Err(flume_err) => {
                                        if flume_err.to_string().contains("disconnected") {
                                            break;
                                        }
                                    }
                                }
                            }
                        });
                    }
                    mdns_daemon = Some(daemon);
                }
                Err(e) => {
                    warn!("mDNS daemon unavailable ({e}); relying on UDP LAN beacon");
                }
            }
        }

        if enable_udp_beacon {
            spawn_udp_beacon(
                device_id,
                device_name,
                os,
                fp_prefix,
                quic_port,
                beacon_port,
                tx,
                shutdown,
            );
        }

        Ok(Self {
            mdns: mdns_daemon,
            service_fullname,
        })
    }

    pub fn shutdown(self) {
        if let Some(daemon) = self.mdns {
            if let Some(fullname) = self.service_fullname {
                if let Ok(rx) = daemon.unregister(&fullname) {
                    let _ = rx.recv_timeout(Duration::from_millis(120));
                }
            }
            if let Ok(rx) = daemon.shutdown() {
                let _ = rx.recv_timeout(Duration::from_millis(120));
            }
        }
    }
}

fn spawn_udp_beacon(
    device_id: String,
    device_name: Arc<RwLock<String>>,
    os: DeviceOs,
    fp_prefix: String,
    quic_port: u16,
    beacon_port: u16,
    tx: mpsc::UnboundedSender<DiscoveredPeer>,
    shutdown: CancellationToken,
) {
    tokio::spawn(async move {
        let std_sock = match build_reuse_udp_socket(beacon_port) {
            Ok(s) => s,
            Err(e) => {
                warn!("UDP discovery listener on port {beacon_port} failed ({e}); using ephemeral sender socket");
                match build_reuse_udp_socket(0) {
                    Ok(s) => s,
                    Err(e2) => {
                        warn!("UDP discovery fallback bind failed: {e2}");
                        return;
                    }
                }
            }
        };
        let sock = match UdpSocket::from_std(std_sock) {
            Ok(s) => Arc::new(s),
            Err(e) => {
                warn!("UDP discovery async wrap failed: {e}");
                return;
            }
        };

        // Receiver loop
        let rx_sock = sock.clone();
        let own_id = device_id.clone();
        let rx_shutdown = shutdown.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 1500];
            loop {
                tokio::select! {
                    _ = rx_shutdown.cancelled() => break,
                    res = rx_sock.recv_from(&mut buf) => {
                        match res {
                            Ok((n, src)) => {
                                if let Ok(pkt) = serde_json::from_slice::<UdpBeaconPacket>(&buf[..n]) {
                                    if pkt.magic == BEACON_MAGIC && pkt.id != own_id && pkt.port > 0 {
                                        let _ = tx.send(DiscoveredPeer {
                                            device_id: pkt.id,
                                            name: pkt.name,
                                            os: pkt.os,
                                            fingerprint_prefix: pkt.fp,
                                            address: src.ip().to_string(),
                                            port: pkt.port,
                                        });
                                    }
                                }
                            }
                            Err(e) => {
                                debug!("UDP beacon recv error: {e}");
                                tokio::time::sleep(Duration::from_millis(250)).await;
                            }
                        }
                    }
                }
            }
        });

        // Sender loop (low CPU: wakes only once every 3.5 seconds)
        let mut interval = tokio::time::interval(Duration::from_millis(3500));
        loop {
            tokio::select! {
                _ = shutdown.cancelled() => break,
                _ = interval.tick() => {
                    let current_name = device_name.read().unwrap().clone();
                    let pkt = UdpBeaconPacket {
                        magic: BEACON_MAGIC.to_string(),
                        v: 1,
                        id: device_id.clone(),
                        name: current_name,
                        os,
                        fp: fp_prefix.clone(),
                        port: quic_port,
                    };
                    if let Ok(bytes) = serde_json::to_vec(&pkt) {
                        let targets = compute_broadcast_targets(beacon_port);
                        for target in targets {
                            let _ = sock.send_to(&bytes, target).await;
                        }
                    }
                }
            }
        }
    });
}

fn build_reuse_udp_socket(port: u16) -> std::io::Result<std::net::UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    {
        let _ = socket.set_reuse_port(true);
    }
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

fn compute_broadcast_targets(port: u16) -> Vec<SocketAddr> {
    let mut targets = vec![SocketAddr::from((Ipv4Addr::BROADCAST, port))];
    if let Some(primary) = crate::preview::probe_primary_lan_ipv4() {
        let o = primary.octets();
        let slash24 = SocketAddr::from((Ipv4Addr::new(o[0], o[1], o[2], 255), port));
        if !targets.contains(&slash24) {
            targets.push(slash24);
        }
    }
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let if_addrs::IfAddr::V4(v4) = iface.addr {
                if let Some(bcast) = v4.broadcast {
                    let sa = SocketAddr::from((bcast, port));
                    if !targets.contains(&sa) {
                        targets.push(sa);
                    }
                }
            }
        }
    }
    targets
}
