use std::env;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::process::exit;
use std::time::{Duration, Instant};

use futures_util::{future::{select, FutureExt}, sink::SinkExt, stream::StreamExt};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::watch;
use warp::{http::header::HeaderValue, reply::Response, Filter, Rejection, Reply};
use rust_embed::Embed;

const FRAME_SIZE: usize = 16 * 16 * 16 * 3;
const PACKET_COUNT: usize = 16;
const PACKET_DATA_SIZE: usize = 768;
const TIMEOUT_MS: u64 = 100;

const USAGE: &str = "tmpnet_webviz [--tmpport PORT] [--webport PORT] [--address ADDR] [--help]\n\nOptions:\n  --tmpport PORT   UDP port for tmpnet input (default: 65506)\n  --webport PORT   HTTP port for the web visualizer (default: 8000)\n  --address ADDR   Local UDP address to bind tmpnet listener (default: 0.0.0.0)\n  --help, -h       Show this help message\n";

#[derive(Embed)]
#[folder = "src/bin/visualizer/embedded/"]
struct Asset;

#[tokio::main]
async fn main() {
    let (tmpnet_port, web_port, bind_address) = parse_args(env::args().skip(1));

    let (frame_tx, frame_rx) = watch::channel(vec![0u8; FRAME_SIZE]);

    tokio::spawn(run_tmpnet_listener(tmpnet_port, bind_address, frame_tx));

    let html_route = warp::path::end().and_then(serve_index);
    let ws_route = warp::path("ws")
        .and(warp::ws())
        .and(with_frame_rx(frame_rx.clone()))
        .map(|ws: warp::ws::Ws, frame_rx| {
            ws.on_upgrade(move |socket| handle_ws(socket, frame_rx))
        });

    let routes = html_route.or(ws_route).with(warp::cors().allow_any_origin());

    let bind_addr = SocketAddr::from(([0, 0, 0, 0], web_port));
    println!("Starting web visualizer on http://{}:{}", bind_address, web_port);
    
    warp::serve(routes).run(bind_addr).await;
}

async fn serve_index() -> Result<impl Reply, Rejection> {
  let asset = Asset::get("index.html").ok_or_else(warp::reject::not_found)?;
  let mut res = Response::new(asset.data.into());
  res.headers_mut().insert("content-type", HeaderValue::from_str("text/html").unwrap());
  Ok(res)
}

fn with_frame_rx(
    frame_rx: watch::Receiver<Vec<u8>>,
) -> impl Filter<Extract = (watch::Receiver<Vec<u8>>,), Error = Infallible> + Clone {
    warp::any().map(move || frame_rx.clone())
}

fn parse_args(mut args: impl Iterator<Item = String>) -> (u16, u16, std::net::IpAddr) {
    let mut tmpnet_port = 65506;
    let mut web_port = 8000;
    let mut bind_address = std::net::IpAddr::from([0, 0, 0, 0]);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--tmpport" => {
                if let Some(value) = args.next() {
                    if let Ok(port) = value.parse::<u16>() {
                        tmpnet_port = port;
                    }
                }
            }
            "--webport" => {
                if let Some(value) = args.next() {
                    if let Ok(port) = value.parse::<u16>() {
                        web_port = port;
                    }
                }
            }
            "--address" => {
                if let Some(value) = args.next() {
                    if let Ok(addr) = value.parse::<std::net::IpAddr>() {
                        bind_address = addr;
                    }
                }
            }
            "--help" | "-h" => {
                println!("{}", USAGE);
                std::process::exit(0);
            }
            _ => {}
        }
    }

    (tmpnet_port, web_port, bind_address)
}

async fn create_reusable_udp_socket(port: u16, bind_address: std::net::IpAddr) -> std::io::Result<UdpSocket> {
    let addr = SocketAddr::new(bind_address, port);
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&addr.into())?;

    let std_socket: std::net::UdpSocket = socket.into();
    UdpSocket::from_std(std_socket)
}

async fn handle_ws(ws: warp::ws::WebSocket, mut frame_rx: watch::Receiver<Vec<u8>>) {
    let (mut ws_tx, mut ws_rx) = ws.split();
    let initial_frame = frame_rx.borrow().clone();

    if ws_tx.send(warp::ws::Message::binary(initial_frame)).await.is_err() {
        return;
    }

    let send_task = async move {
        while frame_rx.changed().await.is_ok() {
            let data = frame_rx.borrow().clone();
            if ws_tx.send(warp::ws::Message::binary(data)).await.is_err() {
                break;
            }
        }
    };

    let recv_task = async move {
        while let Some(result) = ws_rx.next().await {
            if result.is_err() {
                break;
            }
        }
    };

    select(send_task.boxed(), recv_task.boxed()).await;
}

async fn run_tmpnet_listener(
    port: u16,
    bind_address: std::net::IpAddr,
    frame_tx: watch::Sender<Vec<u8>>,
) {
    let socket = match create_reusable_udp_socket(port, bind_address).await {
        Ok(sock) => sock,
        Err(err) => {
            eprintln!("Failed to bind UDP port {} at {}: {}", port, bind_address, err);
            exit(1);
        }
    };
    println!("Listening for tmpnet on UDP port {}:{}", bind_address, port);

    let mut values = vec![0u8; FRAME_SIZE];
    let mut received = vec![false; PACKET_COUNT];
    let mut timeout_start = Instant::now();
    let mut buf = [0u8; 1500];

    loop {
        match socket.recv_from(&mut buf).await {
            Ok((size, _addr)) => {
                if size <= 7 {
                    continue;
                }

                let start_byte = buf[0];
                let type_byte = buf[1];
                let packet_number = buf[4].saturating_sub(1) as usize;
                let total_packets = buf[5] as usize;
                if start_byte != 0x9C || type_byte != 0xDA || total_packets != PACKET_COUNT {
                    continue;
                }
                if packet_number >= PACKET_COUNT || size < 8 {
                    continue;
                }
                let data_end = size.saturating_sub(1);
                if data_end <= 6 {
                    continue;
                }
                let data = &buf[6..data_end];
                if data.len() > PACKET_DATA_SIZE {
                    continue;
                }

                if packet_number == 0 {
                    values.fill(0);
                    received.fill(false);
                }


                let start = packet_number * PACKET_DATA_SIZE;
                values[start..start + data.len()].copy_from_slice(data);
                received[packet_number] = true;
            }
            Err(err) => {
                eprintln!("UDP receive error: {}", err);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }

        let all_received = received.iter().all(|&x| x);
        let timed_out = timeout_start.elapsed() > Duration::from_millis(TIMEOUT_MS);

        if all_received || timed_out {
            let _ = frame_tx.send(values.clone());
            received.fill(false);
            timeout_start = Instant::now();
        }
    }
}
