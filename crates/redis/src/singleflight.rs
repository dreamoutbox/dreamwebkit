use std::collections::HashMap;
use std::mem;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::{Mutex, watch};

#[derive(Clone)]
pub(crate) enum FlightState {
    Pending,
    Completed(Vec<u8>),
    Aborted,
}

pub(crate) enum FlightAcquisition {
    Leader(FlightGuard),
    Waiter(watch::Receiver<FlightState>),
}

pub(crate) struct FlightGuard {
    key: String,
    tx: watch::Sender<FlightState>,
    flights: Arc<Mutex<HashMap<String, watch::Receiver<FlightState>>>>,
    finished: bool,
}

impl FlightGuard {
    pub(crate) async fn complete(mut self, bytes: Vec<u8>) {
        self.flights.lock().await.remove(&self.key);
        // Zero active receivers simply means no concurrent waiters joined this flight.
        let _ = self.tx.send(FlightState::Completed(bytes));
        self.finished = true;
    }

    pub(crate) async fn abort(mut self) {
        self.flights.lock().await.remove(&self.key);
        // Zero active receivers simply means no concurrent waiters joined this flight.
        let _ = self.tx.send(FlightState::Aborted);
        self.finished = true;
    }
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        // Wake any waiters if the leader task panicked or was cancelled mid-flight.
        let _ = self.tx.send(FlightState::Aborted);
        if let Ok(mut map) = self.flights.try_lock() {
            map.remove(&self.key);
        } else if let Ok(handle) = Handle::try_current() {
            let flights = Arc::clone(&self.flights);
            let key = mem::take(&mut self.key);
            handle.spawn(async move {
                flights.lock().await.remove(&key);
            });
        }
    }
}

pub(crate) struct Singleflight {
    flights: Arc<Mutex<HashMap<String, watch::Receiver<FlightState>>>>,
}

impl Singleflight {
    pub(crate) fn new() -> Self {
        Self {
            flights: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub(crate) async fn acquire(&self, key: &str) -> FlightAcquisition {
        let mut map = self.flights.lock().await;
        if let Some(rx) = map.get(key) {
            return FlightAcquisition::Waiter(rx.clone());
        }

        let (tx, rx) = watch::channel(FlightState::Pending);
        map.insert(key.to_owned(), rx);
        FlightAcquisition::Leader(FlightGuard {
            key: key.to_owned(),
            tx,
            flights: Arc::clone(&self.flights),
            finished: false,
        })
    }

    pub(crate) async fn wait_for_bytes(mut rx: watch::Receiver<FlightState>) -> Option<Vec<u8>> {
        let state = rx
            .wait_for(|state| !matches!(state, FlightState::Pending))
            .await
            .ok()?;

        match &*state {
            FlightState::Completed(bytes) => Some(bytes.clone()),
            FlightState::Aborted | FlightState::Pending => None,
        }
    }
}
