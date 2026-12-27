//! Arcade effects and the original wave soundtrack. Only the worker synthesizes sounds or touches the audio device.
//! The OS default is 48 kHz stereo, signed 16-bit little-endian PCM.
use crate::engine::{Event, Kind};
use std::{
    fs::OpenOptions,
    io::Write,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    time::{Duration, Instant},
};

const RATE: usize = 48_000;
const BLOCK: usize = RATE / 200; // 5 ms
const VOICES: usize = 10;

#[derive(Default,Clone,Copy,PartialEq)]
struct Levels { wave:u32, music:u8, effects:u8 }

pub struct Sound {
    levels:Arc<std::sync::Mutex<Levels>>,
    last:Levels,
    tx: SyncSender<(usize, Option<Event>)>,
    generation: Arc<AtomicUsize>,
}

impl Sound {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel(32);
        let generation = Arc::new(AtomicUsize::new(0));
        let state = generation.clone();
        let levels=Arc::new(std::sync::Mutex::new(Levels::default()));
        let controls=levels.clone();
        let _ = std::thread::Builder::new()
            .name("breaker-sfx".into())
            .spawn(move || worker(rx, state, controls));
        Self { tx, generation, levels, last:Levels::default() }
    }

    pub fn set_levels(&mut self,wave:u32,music:u8,effects:u8) {
        let next=Levels{wave,music,effects};
        if next!=self.last {
            self.last=next;
            *self.levels.lock().unwrap()=next;
            // A full queue already guarantees the worker will wake.
            let _=self.tx.try_send((0,None));
        }
    }

    pub fn play(&mut self, event: Event, audio: bool, haptics: bool) {
        if audio {
            let _ = self.tx.try_send((self.generation.load(Ordering::Acquire), Some(event)));
        }
        if haptics {
            // Keep regular brick volleys quiet on the motor.
            let signal = match event {
                Event::Paddle => "tick",
                Event::Launch => "press",
                Event::Pickup(_) | Event::Drive => "commit",
                Event::Wave => "success",
                Event::Shield | Event::Break(Kind::Core) => "warning",
                Event::Lost => "error",
                _ => return,
            };
            violet::haptic(signal);
        }
    }

    pub fn silence(&mut self) {
        // Remains effective even if an entire wave explodes and fills the queue.
        self.generation.fetch_add(1, Ordering::AcqRel);
        let _ = self.tx.try_send((0, None));
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.set_levels(0,0,0);
        self.silence();
    }
}

enum Shape {
    Sine,
    Triangle,
    Saw,
    Square,
    Noise,
}

// Generate one short mono clip per distinct game event, on first use. Effects
// layer a swept oscillator, its accent and (for impacts) a filtered noise burst.
fn synthesize(event: Event) -> Vec<f32> {
    use Event::*;
    use Shape::*;
    let mut clip = Vec::new();
    let mut layer = |shape: Shape, hz: f32, ms: usize, slide: f32, gain: f32| {
        let n = ms * RATE / 1000;
        clip.resize(n.max(clip.len()), 0.0);
        let mut phase = 0.0_f32;
        let mut step = hz / RATE as f32;
        let sweep = slide.powf(1.0 / n as f32);
        let mut seed = 0x5e17_f425_u32;
        let mut previous = 0.0;
        for (i, sample) in clip[..n].iter_mut().enumerate() {
            let s = match shape {
                Sine => (phase * std::f32::consts::TAU).sin(),
                Triangle => 1.0 - (4.0 * phase - 2.0).abs(),
                Saw => 2.0 * phase - 1.0,
                Square => if phase < 0.5 { 1.0 } else { -1.0 },
                Noise => {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let input = seed as i32 as f32 / i32::MAX as f32;
                    let high = input - previous;
                    previous += step * std::f32::consts::TAU * high;
                    high
                }
            };
            phase += step;
            if phase >= 1.0 { phase -= 1.0; }
            step *= sweep;
            let attack = (i as f32 / (RATE / 250) as f32).min(1.0);
            let decay = (n - 1 - i) as f32 / (n - 1) as f32;
            *sample += s * gain * attack * decay * decay * decay;
        }
    };
    match event {
        Hit(k) | Break(k) => {
            let (shape, hz, ms, slide, accent) = match k {
                Kind::Basic => (Triangle, 320., 100, 0.74, 1.18),
                Kind::Armor => (Square, 180., 160, 0.74, 0.72),
                Kind::Explosive => (Saw, 230., 200, 0.74, 1.55),
                Kind::Pulse => (Triangle, 480., 100, 1.82, 1.72),
                Kind::Core => (Saw, 130., 240, 0.74, 2.1),
            };
            let broken = matches!(event, Break(_));
            layer(shape, hz, if broken { ms } else { ms / 2 }, slide, 0.11);
            layer(Sine, hz * accent, ms / 2, 1.16, 0.055);
            if broken && matches!(k, Kind::Core | Kind::Explosive) {
                layer(Noise, 800., 150, 1., 0.09);
                layer(Sine, hz * 0.52, 80, 0.9, 0.032);
            }
        }
        Pickup(key) => {
            let (hz, ms) = match key {
                'W' => (510., 180),
                'M' => (660., 180),
                'S' => (420., 240),
                'B' => (560., 180),
                'P' => (740., 200),
                '+' => (820., 220),
                'L' => (900., 160),
                'X' => (260., 220),
                'C' => (620., 200),
                _ => (520., 160),
            };
            layer(Triangle, hz, ms, 1.6, 0.12);
            layer(Sine, hz * 1.5, ms * 4 / 5, 0.9, 0.06);
            if key == '+' { layer(Triangle, hz * 2., ms * 3 / 5, 1.08, 0.04); }
        }
        Wall | Paddle => {
            let hz = if matches!(event, Paddle) { 402. } else { 310. };
            layer(Triangle, hz, 60, 1.16, 0.08);
            layer(Sine, hz * 1.95, 40, 0.92, 0.028);
        }
        Launch => {
            layer(Square, 380., 80, 1.68, 0.08);
            layer(Triangle, 720., 60, 0.9, 0.035);
        }
        Laser => layer(Square, 880., 45, 1.22, 0.05),
        Lost => {
            layer(Saw, 180., 300, 0.44, 0.12);
            layer(Sine, 110., 220, 0.72, 0.04);
            layer(Noise, 500., 200, 1., 0.08);
        }
        Volley | Shield => {
            layer(Square, 210., 100, 0.78, 0.08);
            layer(Triangle, 420., 60, 0.94, 0.035);
            if matches!(event, Shield) { layer(Noise, 1200., 150, 1., 0.07); }
        }
        Wave => {
            layer(Triangle, 520., 80, 1.18, 0.08);
            layer(Sine, 780., 120, 0.95, 0.05);
        }
        Drive => {
            layer(Saw, 280., 150, 1.92, 0.12);
            layer(Triangle, 560., 220, 1.16, 0.09);
            layer(Sine, 840., 180, 0.94, 0.04);
            layer(Noise, 1000., 80, 1., 0.025);
        }
        Finale => {
            layer(Saw, 240., 140, 1.72, 0.11);
            layer(Triangle, 480., 220, 1.16, 0.08);
            layer(Sine, 96., 300, 0.88, 0.035);
            layer(Noise, 900., 100, 1., 0.035);
        }
    }
    clip
}

#[derive(Default)]
struct Mixer {
    clips: Vec<(Event, Vec<f32>)>,
    // (index into clips, next sample)
    voices: Vec<(usize, usize)>,
}

impl Mixer {
    fn start(&mut self, event: Event) {
        let id = self.clips.iter().position(|(e, _)| *e == event).unwrap_or_else(|| {
            self.clips.push((event, synthesize(event)));
            self.clips.len() - 1
        });
        // A contact chain can destroy dozens of identical bricks on one frame.
        if self.voices.contains(&(id, 0)) { return; }
        if self.voices.len() == VOICES { self.voices.remove(0); }
        self.voices.push((id, 0));
    }

    fn render(&mut self, out: &mut [u8; BLOCK * 4], levels:Levels, mut song:Option<&mut crate::music::Player>) {
        let mut sum = [0.0_f32; BLOCK];
        self.voices.retain_mut(|(id, offset)| {
            let clip = &self.clips[*id].1;
            for (dst, src) in sum.iter_mut().zip(&clip[*offset..]) {
                *dst += src;
            }
            *offset += BLOCK;
            *offset < clip.len()
        });
        for (frame, x) in out.chunks_exact_mut(4).zip(sum) {
            let mut x=x*(levels.effects as f32/100.);
            if levels.music>0 {
                if let Some(p)=song.as_deref_mut() {x+=p.sample()*(levels.music as f32/100.);}
            }
            let pcm = (x / (1.0 + x.abs()) * 30_000.) as i16;
            frame[..2].copy_from_slice(&pcm.to_le_bytes());
            frame[2..].copy_from_slice(&pcm.to_le_bytes());
        }
    }
}

struct Output<W> {
    device: Option<W>,
    // Hold the deadline across incoming events, including level changes.
    retry: Option<(Instant, Duration)>,
    buffer: [u8; BLOCK * 4],
}

impl<W: Write> Output<W> {
    fn new() -> Self {
        Self { device: None, retry: None, buffer: [0; BLOCK * 4] }
    }

    fn remaining(&self, now: Instant) -> Option<Duration> {
        let (at, _) = self.retry?;
        (at > now).then(|| at - now)
    }

    fn send(&mut self, open: impl FnOnce() -> std::io::Result<W>,
            render: impl FnOnce(&mut [u8; BLOCK * 4])) -> bool {
        if self.device.is_none() { self.device = open().ok(); }
        if let Some(device) = &mut self.device {
            // Leave the MP3 playhead alone while the device is unavailable.
            render(&mut self.buffer);
            if device.write_all(&self.buffer).is_ok() {
                self.retry = None;
                return true;
            }
        }
        self.device = None;
        // Opening can succeed even while writes fail. Only a completed block
        // resets the delay, so a broken output cannot cause rapid reopens.
        let delay = self.retry.map_or(Duration::from_millis(250),
            |(_, d)| (d * 2).min(Duration::from_secs(4)));
        self.retry = Some((Instant::now() + delay, delay));
        false
    }
}

fn worker(rx:Receiver<(usize,Option<Event>)>,generation:Arc<AtomicUsize>, controls:Arc<std::sync::Mutex<Levels>>) {
    let mut mix=Mixer::default();
    let mut output=Output::new();
    let mut active=0;
    let mut wave=0;
    let mut song=None;
    let mut due=Instant::now();
    let mut pending=None;
    loop {
        let waiting=output.remaining(Instant::now());
        let current=generation.load(Ordering::Acquire);
        if active!=current {mix.voices.clear();active=current;}
        for (stamp,event) in pending.take().into_iter().chain(rx.try_iter().take(32)) {
            // Effects are time-sensitive. Never replay a backlog after recovery.
            if waiting.is_none() && stamp==active {
                if let Some(fx)=event {mix.start(fx);}
            }
        }
        let levels=*controls.lock().unwrap();
        if levels.wave!=wave {
            wave=levels.wave;
            song=None;
        }
        if levels.music>0 && wave!=0 && song.is_none() {
            song=crate::music::Player::new(wave);
        }
        if levels.effects==0 {mix.voices.clear();}
        if mix.voices.is_empty() && (levels.music==0 || song.is_none()) {
            output.device=None;
            let Ok(msg)=rx.recv() else {return};
            pending=Some(msg);
            due=Instant::now();
            continue;
        }
        if let Some(wait)=waiting {
            pending=match rx.recv_timeout(wait) {
                Ok(msg)=>Some(msg),
                Err(mpsc::RecvTimeoutError::Timeout)=>None,
                Err(mpsc::RecvTimeoutError::Disconnected)=>return,
            };
            due=Instant::now();
            continue;
        }
        if !output.send(
            || OpenOptions::new().write(true).open("/dev/violet/audio"),
            |buffer| mix.render(buffer,levels,song.as_mut()),
        ) {
            mix.voices.clear();
            continue;
        }
        due+=Duration::from_millis(5);
        if due+Duration::from_millis(20)<Instant::now() {due=Instant::now();}
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;

    #[test]
    fn device_outage_skips_decode_and_caps_reopen_delay() {
        let mut output = Output::<Vec<u8>>::new();
        for ms in [250, 500, 1000, 2000, 4000, 4000] {
            assert!(!output.send(|| Err(std::io::ErrorKind::NotFound.into()),
                                 |_| panic!("decoded without an output")));
            let (deadline, delay) = output.retry.unwrap();
            assert_eq!(delay, Duration::from_millis(ms));
            let left = Duration::from_millis(10);
            assert_eq!(output.remaining(deadline - left), Some(left));
            assert_eq!(output.remaining(deadline), None);
        }
        assert!(output.send(|| Ok(Vec::new()), |pcm| pcm.fill(9)));
        assert_eq!(output.device.as_ref().unwrap(), &[9; BLOCK * 4]);
        assert!(output.retry.is_none());
        assert!(output.send(|| panic!("reopened working output"), |_| {}));
    }

    #[test]
    fn reopening_does_not_reset_delay_when_writes_fail() {
        let mut output = Output::new();
        for ms in [250, 500] {
            // An empty slice accepts no bytes, so write_all returns WriteZero.
            assert!(!output.send(|| Ok(&mut [][..]), |_| {}));
            assert!(output.device.is_none());
            assert_eq!(output.retry.unwrap().1, Duration::from_millis(ms));
        }
    }

    #[test]
    fn effects_have_audible_peaks_and_silent_edges() {
        let mut events = vec![Launch, Laser, Shield, Volley, Lost, Wave, Drive, Finale, Paddle, Wall];
        events.extend("WMSBP+LXC".chars().map(Pickup));
        for kind in [Kind::Basic, Kind::Armor, Kind::Explosive, Kind::Pulse, Kind::Core] {
            events.extend([Hit(kind), Break(kind)]);
        }
        for event in events {
            let clip = synthesize(event);
            assert_eq!(clip[0], 0.0);
            assert_eq!(*clip.last().unwrap(), 0.0);
            assert!(clip.iter().any(|s| s.abs() > 0.02), "{event:?}");
            assert!(clip.iter().all(|s| s.abs() < 0.5));
        }
    }

    #[test]
    fn chains_coalesce_and_mix_to_bounded_stereo() {
        let mut mixer = Mixer::default();
        for _ in 0..100 { mixer.start(Break(Kind::Explosive)); }
        assert_eq!(mixer.voices.len(), 1);
        for key in "WMSBP+LXC".chars() { mixer.start(Pickup(key)); }
        mixer.start(Lost);
        assert_eq!(mixer.voices.len(), VOICES);
        let mut pcm = [0; BLOCK * 4];
        for block in 0..60 {
            mixer.render(&mut pcm,Levels{effects:100,..Default::default()},None);
            assert!(pcm.chunks_exact(4).all(|f| f[..2] == f[2..]));
            let peak = pcm.chunks_exact(4)
                .map(|f| i16::from_le_bytes([f[0], f[1]]).unsigned_abs())
                .max().unwrap();
            assert!(peak < 30_000);
            if block < 10 { assert!(peak > 100); }
            // The final fraction of the smooth tail quantizes to silence.
            if block == 59 { assert_eq!(peak, 0); }
        }
        assert!(mixer.voices.is_empty());
        mixer.render(&mut pcm,Levels{effects:100,..Default::default()},None);
        assert_eq!(pcm, [0; BLOCK * 4]);
    }

    #[test]
    fn pausing_supersedes_a_full_queue_and_muted_events_stay_out() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut sound = Sound { tx, generation: Arc::default(),levels:Arc::default(),last:Levels::default() };
        sound.play(Launch, false, false);
        assert!(rx.try_recv().is_err());
        sound.play(Paddle, true, false);
        sound.silence();
        let (old, _) = rx.try_recv().unwrap();
        assert_ne!(old, sound.generation.load(Ordering::Acquire));
        sound.play(Launch, true, false);
        let (new, _) = rx.try_recv().unwrap();
        assert_ne!(old, new);
    }
}

#[test]
fn independent_gain_and_music_pause() {
    fn peak(music:u8,effects:u8)->i32 {
        let mut m=Mixer::default();
        let mut song=crate::music::Player::new(1).unwrap();
        let mut out=[0;BLOCK*4];
        let mut peak=0;
        for i in 0..600 {
            if i==0 {m.start(Event::Launch);}
            m.render(&mut out,Levels{music,effects,wave:1},Some(&mut song));
            for f in out.chunks_exact(4) {
                peak=peak.max((i16::from_le_bytes([f[0],f[1]]) as i32).abs());
            }
        }
        peak
    }
    assert_eq!(peak(0,0),0);
    assert!(peak(30,0)>0 && peak(90,0)>peak(30,0));
    assert!(peak(0,30)>0 && peak(0,90)>peak(0,30));
}
