use laravel::cache::{self, Lock};
use laravel::prelude::*;
use laravel::task;

use crate::config::agents::Agents;

/// The places for agent runs under the limit of simultaneous runs. Each place is a cache lock, so the limit holds
/// across the server and the queue worker, which are separate processes.
#[derive(Clone, Copy, Debug)]
pub struct Slots {
    limit: usize,
}

/// A place held by one run. It expires on its own if the process holding it dies, unless refreshed.
#[derive(Debug)]
pub struct Slot {
    lock: Lock,
}

impl Slots {
    pub fn new(limit: usize) -> Self {
        Self { limit: limit.max(1) }
    }

    pub fn configured() -> Self {
        Self::new(laravel::config().section::<Agents>().max_concurrent_runs)
    }

    /// The places work that starts on its own may take: all but one, kept for what the reviewer asks meanwhile.
    pub fn in_background(self) -> Self {
        Self::new(self.limit - 1)
    }

    /// Takes a free place, or `None` when all of them are taken.
    pub async fn try_acquire(&self) -> laravel::Result<Option<Slot>> {
        // The last one first, as work in the background can't take it...
        for index in (0..self.limit).rev() {
            let lock = cache::lock(&format!("agent-run-slot-{index}"), 1.minute())?;

            if lock.acquire().await? {
                return Ok(Some(Slot { lock }));
            }
        }

        Ok(None)
    }

    /// Waits until a place is free and takes it.
    pub async fn acquire(&self) -> laravel::Result<Slot> {
        loop {
            if let Some(slot) = self.try_acquire().await? {
                return Ok(slot);
            }

            task::sleep(1.second()).await;
        }
    }
}

impl Slot {
    /// Keeps the place for another minute. A run calls it while it works.
    pub async fn refresh(&self) -> laravel::Result<()> {
        self.lock.refresh().await?;

        Ok(())
    }

    pub async fn release(self) -> laravel::Result<()> {
        self.lock.release().await?;

        Ok(())
    }
}
