mod tpm2;
use std::thread;
use std::sync::mpsc;

use tpm2::create_frame;

fn main() {
    println!("Accesing COM6...");
    let mut port = serialport::new("COM6", 800000 ).open().unwrap();


    let artnet = artnet_reciever::ArtnetRecieverBuilder::default().build().unwrap();



    let mut led_values = vec![0; 12288];
    let mut internal_led_values: Vec<u8> = vec![0;12288];
    //fill [0..30] with 255
    for i in 0..16*3 {
        led_values[i] = 255;
    }
    //fill with repeating 5, 3, 255
    // for i in 0..12288 {
    //     internal_led_values[i] = match i % 3 {
    //         0 => 100,
    //         1 => 0,
    //         2 => 100,
    //         _ => 0,
    //     };
    // }

    let (tx, rx) = mpsc::sync_channel(1);
    let _ = thread::spawn(move || {
        loop {
            if let Ok(frame) = rx.try_recv() {
                internal_led_values = frame;
            }
            port.write_all(&create_frame(&internal_led_values)).unwrap();
            //speep
            // std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });

    //Artnet loop
    
    // for (_, packet) in artnet {
    //     //Clone the packet into led_values at position n
    //     let universe: u16 = packet.port_address.into();
    //     let n: usize = universe as usize * 512;
    //     led_values.splice(n..n + 512, packet.data.as_ref().iter().cloned());
    //     //Send the led_values to the thread
    //     let _ = tx.try_send(led_values.clone());
    // }
    while true {
        //bitshift led_values
        led_values.rotate_right(16*3);
        let _ = tx.try_send(led_values.clone());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    



}


struct Cube {
    leds: [[[u8; 16]; 16]; 16]
    
}

impl Cube {
    fn new() -> Cube {
        Cube {
            leds: [[[0; 16]; 16]; 16]
        }
    }
    fn set_led(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.leds[x][y][z] = value;
    }
    fn get_led(&self, x: usize, y: usize, z: usize) -> u8 {
        self.leds[x][y][z]
    }
    fn get_frame(&self) -> Vec<u8> {
        let mut frame: Vec<u8> = Vec::new();
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    frame.push(self.leds[x][y][z]);
                }
            }
        }
        frame
    }
}