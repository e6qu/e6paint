//! Run Loro work outside the socket executor.

use std::{sync::Arc, thread};

use tokio::sync::Semaphore;

#[derive(Clone, Copy)]
pub(crate) enum Work {
    Edit,
    Snapshot,
    Restore,
}

#[derive(Clone)]
pub(crate) struct RoomWork {
    workers: Arc<Semaphore>,
    maintenance: Arc<Semaphore>,
    restores: Arc<Semaphore>,
}

impl RoomWork {
    pub(crate) fn new() -> Result<Self, String> {
        let parallelism = thread::available_parallelism()
            .map_err(|error| format!("Could not size the room worker pool: {error}"))?;
        Ok(Self::with_slots(parallelism.get().max(3)))
    }

    pub(crate) fn with_slots(slots: usize) -> Self {
        Self {
            workers: Arc::new(Semaphore::new(slots)),
            // Reserve capacity for edits and keep restores from filling every snapshot slot.
            maintenance: Arc::new(Semaphore::new(slots - 1)),
            restores: Arc::new(Semaphore::new(slots - 2)),
        }
    }

    pub(crate) async fn run<T: Send + 'static>(
        &self,
        work: Work,
        operation: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let restores = match work {
            Work::Restore => Some(permit(&self.restores).await?),
            _ => None,
        };
        let maintenance = match work {
            Work::Restore | Work::Snapshot => Some(permit(&self.maintenance).await?),
            Work::Edit => None,
        };
        let worker = permit(&self.workers).await?;
        tokio::task::spawn_blocking(move || {
            let _worker = worker;
            let _maintenance = maintenance;
            let _restore = restores;
            operation()
        })
        .await
        .map_err(|error| error.to_string())?
    }
}

async fn permit(semaphore: &Arc<Semaphore>) -> Result<tokio::sync::OwnedSemaphorePermit, String> {
    semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn restoration_leaves_capacity_for_snapshots_and_edits()
    -> Result<(), Box<dyn std::error::Error>> {
        let workers = RoomWork::with_slots(3);
        let (started, running) = oneshot::channel();
        let (release, paused) = mpsc::channel();
        let background = {
            let workers = workers.clone();
            tokio::spawn(async move {
                workers
                    .run(Work::Restore, move || {
                        started.send(()).map_err(|_| "worker observer left")?;
                        paused
                            .recv_timeout(Duration::from_secs(5))
                            .map_err(|error| error.to_string())
                    })
                    .await
            })
        };
        running.await?;
        let waiting = workers.run(Work::Restore, || Ok(()));
        tokio::pin!(waiting);
        assert!(futures_util::poll!(&mut waiting).is_pending());
        let snapshot = tokio::time::timeout(
            Duration::from_secs(2),
            workers.run(Work::Snapshot, || Ok(41)),
        )
        .await;
        let edit =
            tokio::time::timeout(Duration::from_secs(2), workers.run(Work::Edit, || Ok(42))).await;
        release.send(())?;
        assert_eq!(snapshot??, 41);
        assert_eq!(edit??, 42);
        background.await??;
        waiting.await?;
        Ok(())
    }
}
