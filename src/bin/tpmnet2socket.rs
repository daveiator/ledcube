use socket2::Socket;
use std::net::UdpSocket;
use std::os::unix::net::UnixStream;
use std::net::{Shutdown, SocketAddr};
 use std::io::Write;
 

const TIMEOUT: u64 = 100; //in milliseconds

fn main() {
    let socket_path_name = std::env::args().nth(1).expect("Please provide a socket path as the first argument");
    let tpm_port = if let Some(port_str) = std::env::args().nth(2) {
        port_str.parse::<u16>().expect("Please provide a valid tpm port number as the second argument")
    } else {
        println!("No tpm port provided, defaulting to 65506");
        65506
    };

    //connecting to unix socket
    println!("Connecting to unix socket at path: {}", socket_path_name);
    let mut socket = UnixStream::connect(socket_path_name).expect("Failed to connect to the unix socket");

    //connecting to tpm port
    println!("Connecting to tpm port: {}", tpm_port);
    let udp_port = Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP)).unwrap();
    udp_port.set_reuse_address(true).unwrap();
    udp_port.bind(&SocketAddr::from(([0, 0, 0, 0], tpm_port)).into()).unwrap();
    let udp_port: UdpSocket = udp_port.into();

    let mut values: [u8; 12288] = [0; 12288];
    //data is sent in blocks of 768 bytes aka 16 blocks total
    let mut blocks_recieved = [false; 16];
    let mut timeout_start = std::time::Instant::now();
    loop {
        let mut buffer = [0; 1000];
        let size = udp_port.recv(&mut buffer).unwrap();
        if size > 7 {
            let start_byte = buffer[0];
            let type_byte = buffer[1];
            let _frame_size: u16 = u16::from_be_bytes([buffer[2], buffer[3]]);
            let packet_number= buffer[4].saturating_sub(1) as usize;
            let total_packets = buffer[5] as usize;
            let data = &buffer[6..size.saturating_sub(1)];
            if start_byte != 0x9C {
                //invalid packet, ignore
                continue;
            }
            if type_byte != 0xDA {
                //no data frame, ignore
                continue;
            }
            if total_packets != 16 {
                //invalid packet, ignore
                continue;
            }
            if packet_number >= total_packets {
                //invalid packet, ignore
                continue;
            }
            if data.len() > 768 {
                //invalid packet, ignore
                continue;
            }

            if packet_number == 0 {
                //reset values and blocks received on first packet
                values = [0; 12288];
                blocks_recieved = [false; 16];
            }            

            values[(packet_number as usize) * 768..(packet_number as usize) * 768 + data.len()].copy_from_slice(data);
            blocks_recieved[packet_number as usize] = true;
        }

        if blocks_recieved.iter().all(|&x| x) || timeout_start.elapsed() > std::time::Duration::from_millis(TIMEOUT) {
            if let Err(e) = socket.write_all(&values) {
                println!("Failed to send values to socket: {}", e);
                socket.shutdown(Shutdown::Both).expect("Failed to shutdown socket");
            }
            //reset universes received
            blocks_recieved = [false; 16];
            timeout_start = std::time::Instant::now();
        }
    }

}