//! Run Loro work outside the socket executor.

use std::{sync::Arc, thread};

use tokio::sync::Semaphore;

#[derive(Clone, Copy)]
pub(crate) enum Work {
    Edit,
    Snapshot,
    Restore,
    Checkpoint,
}

#[derive(Clone)]
pub(crate) struct RoomWork {
    workers: Arc<Semaphore>,
    maintenance: Arc<Semaphore>,
    restores: Arc<Semaphore>,
    checkpoints: Arc<Semaphore>,
}

impl RoomWork {
    pub(crate) fn new() -> Result<Self, String> {
        let parallelism = thread::available_parallelism()
            .map_err(|error| format!("Could not size the room worker pool: {error}"))?;
        Ok(Self::with_slots(parallelism.get()))
    }

    pub(crate) fn with_slots(slots: usize) -> Self {
        let slots = slots.max(4);
        Self {
            workers: Arc::new(Semaphore::new(slots)),
            // Each limit leaves a slot for the next class of work.
            maintenance: Arc::new(Semaphore::new(slots - 1)),
            restores: Arc::new(Semaphore::new(slots - 2)),
            checkpoints: Arc::new(Semaphore::new(slots - 3)),
        }
    }

    pub(crate) async fn run<T: Send + 'static>(
        &self,
        work: Work,
        operation: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        // Take the smallest limit first so queued checkpoints hold no shared permits.
        let checkpoint = match work {
            Work::Checkpoint => Some(permit(&self.checkpoints).await?),
            _ => None,
        };
        let restore = match work {
            Work::Restore | Work::Checkpoint => Some(permit(&self.restores).await?),
            _ => None,
        };
        let maintenance = match work {
            Work::Snapshot | Work::Restore | Work::Checkpoint => {
                Some(permit(&self.maintenance).await?)
            }
            Work::Edit => None,
        };
        let worker = permit(&self.workers).await?;
        tokio::task::spawn_blocking(move || {
            let _worker = worker;
            let _maintenance = maintenance;
            let _restore = restore;
            let _checkpoint = checkpoint;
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
    async fn busy_checkpoints_leave_capacity_for_a_restore_snapshot_and_edit()
    -> Result<(), Box<dyn std::error::Error>> {
        let workers = RoomWork::with_slots(1);
        let mut running = Vec::new();
        for work in [Work::Checkpoint, Work::Restore, Work::Snapshot] {
            let (started, confirmed) = oneshot::channel();
            let (release, paused) = mpsc::channel();
            let pool = workers.clone();
            let job = tokio::spawn(async move {
                pool.run(work, move || {
                    started.send(()).map_err(|_| "worker observer left")?;
                    paused
                        .recv_timeout(Duration::from_secs(5))
                        .map_err(|error| error.to_string())
                })
                .await
            });
            tokio::time::timeout(Duration::from_secs(2), confirmed).await??;
            running.push((release, job));
        }
        assert_eq!(workers.restores.available_permits(), 0);
        let waiting = workers.run(Work::Checkpoint, || Ok(()));
        tokio::pin!(waiting);
        assert!(futures_util::poll!(&mut waiting).is_pending());
        let edit =
            tokio::time::timeout(Duration::from_secs(2), workers.run(Work::Edit, || Ok(42))).await;
        for (release, job) in running {
            release.send(())?;
            job.await??;
        }
        assert_eq!(edit??, 42);
        waiting.await?;
        Ok(())
    }
}
