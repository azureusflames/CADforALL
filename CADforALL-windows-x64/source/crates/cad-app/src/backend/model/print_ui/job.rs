//! Background analysis of the current bodies.

use cad_inspect::print::report::{analyze, BodyReport};
use cad_inspect::print::PrintSettings;
use cad_kernel::Solid;
use cad_model::BodyId;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

pub struct BodyResult {
    pub id: BodyId,
    pub name: String,
    pub solid: Arc<Solid>,
    pub report: BodyReport,
}

pub struct Results {
    pub generation: u64,
    pub settings: PrintSettings,
    pub bodies: Vec<BodyResult>,
    pub key: u64,
}

pub enum Poll {
    Pending,
    Ready(Vec<BodyResult>),
    Disconnected,
}

pub struct Job {
    pub generation: u64,
    pub settings: PrintSettings,
    rx: Receiver<Vec<BodyResult>>,
}

impl Job {
    pub fn spawn(generation: u64, settings: PrintSettings, bodies: Vec<(BodyId, String, Arc<Solid>)>) -> Job {
        let (tx, rx) = channel();
        let s = settings.clone();
        std::thread::spawn(move || {
            let out = bodies.into_iter().map(|(id, name, solid)| BodyResult { report: analyze(&solid, &s), id, name, solid }).collect();
            let _ = tx.send(out);
        });
        Job { generation, settings, rx }
    }

    /// Finished results, or disconnected if the worker exited without sending.
    pub fn poll(&self) -> Poll {
        match self.rx.try_recv() {
            Ok(v) => Poll::Ready(v),
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => Poll::Disconnected,
        }
    }
}
