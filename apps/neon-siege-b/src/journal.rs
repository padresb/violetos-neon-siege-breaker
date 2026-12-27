//! Keep one known-good checkpoint while writing the next. Only the main
//! thread serializes a game. The writer sees immutable snapshots, never Game.
use super::Session;
use std::{fs, io::{self, Read}, path::{Path, PathBuf}, sync::{Arc,mpsc::{self,Receiver,SyncSender,TryRecvError}}, time::{Duration,Instant}};

type Snapshot = Arc<[u8]>;
type Receipt = io::Result<Snapshot>;

#[derive(Default)]
pub(super) struct Journal {
    last: Option<Snapshot>,
    protected: Option<&'static str>,
    recovered: bool,
    writer: Option<SyncSender<Write>>,
    pending: Option<Receiver<Receipt>>,
    retry_at: Option<Instant>,
    failures: u8,
}

struct Write {
    dir: PathBuf,
    backup: Option<Snapshot>,
    bytes: Snapshot,
    reply: mpsc::Sender<Receipt>,
}

// Violet defers write-back. Sync the final name so quota and device errors
// reach us before the snapshot becomes eligible to replace the backup.
fn replace(dir:&Path, name:&str, bytes:&[u8]) -> io::Result<()> {
    let tmp=dir.join("run.tmp");
    let dest=dir.join(name);
    fs::write(&tmp,bytes)?;
    fs::rename(tmp,&dest)?;
    fs::File::open(dest)?.sync_all()
}

impl Write {
    fn commit(&self)->io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        // Seed both copies for the very first save. Never copy the on-disk
        // primary onto a good backup after a read or decode failure.
        if let Some(backup)=&self.backup {replace(&self.dir,"run.bak",backup)?;}
        replace(&self.dir,"run",&self.bytes)
    }

    fn finish(self) {
        let result=self.commit().map(|_|self.bytes);
        let _=self.reply.send(result);
    }
}

fn read(dir:&Path, name:&str)->io::Result<Option<Vec<u8>>> {
    const MAX:u64=256*1024; // Both bounded game records plus preferences.
    let file=match fs::File::open(dir.join(name)) {
        Ok(f)=>f,
        Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(None),
        Err(e)=>return Err(e),
    };
    let mut bytes=Vec::new();
    file.take(MAX+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64>MAX {return Err(io::ErrorKind::InvalidData.into());}
    Ok(Some(bytes))
}

impl Session {
    pub fn save_notice(&self)->Option<&'static str> {
        if let Some(msg)=self.journal.protected {Some(msg)}
        else if self.error {Some("Save failed · Check storage · Retrying")}
        else if self.journal.recovered {Some("Restored the previous save")}
        else {None}
    }

    fn protect(msg:&'static str)->Self {
        let mut ui=Self::new();
        ui.journal.protected=Some(msg);
        ui.error=true;
        ui
    }

    pub fn load(dir:&Path)->Self {
        let primary=match read(dir,"run") {
            Ok(bytes)=>bytes,
            Err(_)=>return Self::protect("Can’t read save · Saving off · Reopen to retry"),
        };
        if let Some(bytes)=&primary {
            if let Some(mut ui)=Self::decode(bytes) {
                ui.journal.last=primary.map(Into::into);
                return ui;
            }
            // A downgrade must never overwrite a newer session or embedded
            // game format just because the previous backup still decodes.
            if Self::checked_body(bytes).is_some() ||
                (bytes.starts_with(b"NSB") && bytes.get(3).is_some_and(|v| *v>b'2')) {
                return Self::protect("Incompatible save protected · Saving off");
            }
        }
        match read(dir,"run.bak") {
            Ok(Some(bytes))=>if let Some(mut ui)=Self::decode(&bytes) {
                ui.journal.last=Some(bytes.into());
                ui.journal.recovered=true;
                return ui;
            },
            Ok(None) if primary.is_none()=>return Self::new(),
            _=>{}
        }
        Self::protect("Save unreadable · Original kept · Saving off")
    }

    pub fn save_wait(&self, now:Instant)->Duration {
        if self.journal.pending.is_some() {return Duration::from_millis(50);}
        self.journal.retry_at.map_or(Duration::from_secs(60),|t| t.saturating_duration_since(now))
    }

    fn receive_save(&mut self, now:Instant, wait:bool) {
        let Some(pending)=&self.journal.pending else {return};
        let outcome=if wait {pending.recv().ok()} else {
            match pending.try_recv() {
                Ok(result)=>Some(result),
                Err(TryRecvError::Empty)=>return,
                Err(TryRecvError::Disconnected)=>None,
            }
        };
        let j=&mut self.journal;
        j.pending=None;
        if let Some(Ok(snapshot))=outcome {
            j.last=Some(snapshot);
            j.recovered=false;
            j.failures=0;
            j.retry_at=None;
            self.error=false;
        } else {
            self.error=true;
            self.dirty=true;
            j.retry_at=Some(now+Duration::from_secs(1<<j.failures));
            j.failures=(j.failures+1).min(5);
        }
    }

    // One outstanding job at most. Changes made during a write remain dirty
    // and are folded into the next snapshot, including after a failed sync.
    pub fn poll_save(&mut self, dir:&Path, now:Instant) {
        self.receive_save(now,false);
        if !self.dirty || self.journal.pending.is_some() ||
            self.journal.protected.is_some() || self.journal.retry_at.is_some_and(|t|now<t) {return;}
        let bytes=self.encode();
        self.dirty=false;
        let j=&mut self.journal;
        if j.last.as_deref()==Some(bytes.as_slice()) && !self.error {return;}
        if j.writer.is_none() {
            let (tx,rx)=mpsc::sync_channel::<Write>(1);
            if std::thread::Builder::new().name("siege-save".into()).spawn(move || {
                while let Ok(job)=rx.recv() {job.finish();}
            }).is_ok() {j.writer=Some(tx);}
        }
        let (reply,receipt)=mpsc::channel();
        j.pending=Some(receipt);
        let bytes:Snapshot=bytes.into();
        // If we loaded the backup, it is already current. Leave the only
        // intact copy alone until the new primary is safely committed.
        let backup=(!j.recovered).then(||j.last.as_ref().unwrap_or(&bytes).clone());
        let job=Write{dir:dir.into(),backup,bytes,reply};
        // Preserve progress even if the system cannot allocate a worker.
        if let Some(tx)=&j.writer {
            if let Err(e)=tx.send(job) {j.writer=None; e.0.finish();}
        } else {job.finish();}
    }

    // Used on shutdown. Serialize behind any active write, then commit the
    // latest state even when a normal retry would still be backing off.
    pub fn save(&mut self,dir:&Path) {
        let now=Instant::now();
        self.receive_save(now,true);
        self.journal.retry_at=None;
        self.poll_save(dir,now);
        self.receive_save(now,true);
    }
}
