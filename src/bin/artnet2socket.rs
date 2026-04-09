use artnet_reciever::ArtnetRecieverBuilder;
use artnet_protocol::PortAddress;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::io::prelude::*;

const TIMEOUT: u64 = 100; //in milliseconds

fn main () {

    let socket_path_name = std::env::args().nth(1).expect("Please provide a socket path as the first argument");
    let artnet_port = if let Some(port_str) = std::env::args().nth(2) {
        port_str.parse::<u16>().expect("Please provide a valid artnet port number as the second argument")
    } else {
        println!("No artnet port provided, defaulting to 6454");
        6454
    };

    //connecting to unix socket
    println!("Connecting to unix socket at path: {}", socket_path_name);
    let mut socket = UnixStream::connect(socket_path_name).expect("Failed to connect to the unix socket");

    //connecting to artnet port
    println!("Connecting to artnet port: {}", artnet_port);
    let artnet = ArtnetRecieverBuilder::default()
        .port(artnet_port)
        .build().unwrap();

    let mut values: [u8; 12288] = [0; 12288];
    let mut universes_received = [false; 25];
    let mut timeout_start = std::time::Instant::now();
    loop {
        let (_, packet) = artnet.recv().unwrap();
        let universe = packet.port_address;
        let channels: Vec<u8> = packet.to_bytes().unwrap()[8..].to_vec();
        
        if let Some(i) = <PortAddress as TryInto<u16>>::try_into(universe).ok() {
            //each universe contains 170 leds aka 510 channels
            // 4096 leds / 170 leds per universe = 25 universes are needed
            if i <= 24 {
                values[(i as usize) * 510..(i as usize) * 510 + channels.len()].copy_from_slice(&channels);
                universes_received[i as usize] = true;
            }
        }

        if universes_received.iter().all(|&x| x) || timeout_start.elapsed() > std::time::Duration::from_millis(TIMEOUT) {
            if let Err(e) = socket.write_all(&values) {
                println!("Failed to send values to socket: {}", e);
                socket.shutdown(Shutdown::Both).expect("Failed to shutdown socket");
            }
            //reset universes received
            universes_received = [false; 25];
            timeout_start = std::time::Instant::now();
        }
    }
}