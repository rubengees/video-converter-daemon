use crate::utils::data_dir;
use anyhow::{Context, Result};
use fd_lock::{RwLock, RwLockWriteGuard};
use std::fs::{File, OpenOptions, create_dir_all};
use std::io::ErrorKind;

const LOCK_FILE_NAME: &str = "daemon.lock";

pub(crate) struct SingleInstanceLock {
    lock: RwLock<File>,
}

impl SingleInstanceLock {
    pub(crate) fn acquire() -> Result<Self> {
        let dir = data_dir();

        create_dir_all(&dir)
            .with_context(|| format!("Failed to create data directory {}", dir.display()))?;

        let lock_path = dir.join(LOCK_FILE_NAME);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .with_context(|| format!("Failed to open lock file {}", lock_path.display()))?;

        Ok(Self {
            lock: RwLock::new(file),
        })
    }

    pub(crate) fn try_lock(&mut self) -> Result<Option<RwLockWriteGuard<'_, File>>> {
        match self.lock.try_write() {
            Ok(guard) => Ok(Some(guard)),
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(error).context("Failed to acquire single-instance lock"),
        }
    }
}
