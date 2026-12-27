//! Offline, one MP3 frame at a time on the audio thread. pack-music.sh produces
//! MPEG-2 Layer III mono, 32 kb/s at 16 kHz (144 bytes per 576 samples).
use symphonia_bundle_mp3::MpaDecoder;
use symphonia_core::{
    audio::{AudioBufferRef,Signal},
    codecs::{CODEC_TYPE_MP3,CodecParameters,Decoder,DecoderOptions},
    formats::Packet,
};

const TRACKS:[&[u8];9]=[
    include_bytes!("../music/1.mp3"),include_bytes!("../music/2.mp3"),
    include_bytes!("../music/3.mp3"),include_bytes!("../music/4.mp3"),
    include_bytes!("../music/5.mp3"),include_bytes!("../music/6.mp3"),
    include_bytes!("../music/7.mp3"),include_bytes!("../music/8.mp3"),
    include_bytes!("../music/9.mp3"),
];

pub struct Player {
    wave:u32, decoder:MpaDecoder, offset:usize, samples:[f32;576], pos:usize, prev:f32,
}
impl Player {
    pub fn new(wave:u32)->Option<Self> {
        let decoder=MpaDecoder::try_new(CodecParameters::new().for_codec(CODEC_TYPE_MP3),
            &DecoderOptions::default()).ok()?;
        Some(Self{wave,decoder,offset:0,samples:[0.;576],pos:1728,prev:0.})
    }
    fn refill(&mut self)->bool {
        let data=TRACKS[(self.wave.saturating_sub(1) as usize)%TRACKS.len()];
        if self.offset>=data.len() {
            self.offset=0;
            self.decoder.reset();
        }
        let Some(bytes)=data.get(self.offset..self.offset+144) else {return false};
        let packet=Packet::new_from_slice(0,(self.offset*4) as u64,576,bytes);
        self.offset+=144;
        let Ok(AudioBufferRef::F32(buf))=self.decoder.decode(&packet) else {return false};
        if buf.frames()!=576 {return false;}
        self.samples.copy_from_slice(buf.chan(0));
        self.pos=0;
        true
    }
    pub fn sample(&mut self)->f32 {
        if self.pos==1728 && !self.refill() {self.samples.fill(0.);self.pos=0;}
        // Linear interpolation to the device's 48 kHz stereo rate.
        let next=self.samples[self.pos/3];
        let out=self.prev+(next-self.prev)*((self.pos%3+1) as f32/3.);
        self.pos+=1;
        if self.pos%3==0 {self.prev=next;}
        out
    }
}

#[test]
fn all_music_decodes_and_loops() {
    for (i,track) in TRACKS.iter().enumerate() {
        assert_eq!(track.len()%144,0);
        let mut p=Player::new(i as u32+1).unwrap();
        let mut peak=0f32;
        for _ in 0..track.len()/144 {
            assert!(p.refill());
            for &v in &p.samples {peak=peak.max(v.abs());}
        }
        assert!(peak>0.05 && p.refill());
        assert_eq!(p.offset,144);
    }
}
