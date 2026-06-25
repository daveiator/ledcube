pub mod bytes {
    pub const START_SERIAL: u8 = 0xC9;    

    pub const TYPE_DATA: u8 = 0xDA;
    pub const _TYPE_COMMAND: u8 = 0xC0;
    pub const _TYPE_ACNOWLEDGE: u8 = 0xAC;
    pub const _TYPE_ANSWER: u8 = 0xAD;

    pub const END_SERIAL: u8 = 0x36;
}

pub fn create_frame(data_bytes: &Vec<u8>) -> Vec<u8> {
    let frame_size: [u8; 2] = [(data_bytes.len() >> 8) as u8, data_bytes.len() as u8];

    let mut frame: Vec<u8> = Vec::new();
    frame.push(bytes::START_SERIAL);
    frame.push(bytes::TYPE_DATA);
    frame.push(frame_size[0]);
    frame.push(frame_size[1]);
    frame.append(&mut data_bytes.clone());
    frame.push(bytes::END_SERIAL);

    frame
}
