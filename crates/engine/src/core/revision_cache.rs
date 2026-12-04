use std::sync::{Arc, Mutex, PoisonError};

pub(super) struct RevisionCache<T>(Mutex<Option<(u64, Arc<T>)>>);

impl<T> Default for RevisionCache<T> {
    fn default() -> Self {
        RevisionCache(Mutex::new(None))
    }
}

impl<T> std::fmt::Debug for RevisionCache<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RevisionCache")
    }
}

impl<T> RevisionCache<T> {
    pub(super) fn prepare(&self, revision: u64, build: impl FnOnce() -> T) {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.as_ref().is_some_and(|(built_at, _)| *built_at >= revision) {
            return;
        }
        *guard = Some((revision, Arc::new(build())));
    }

    pub(super) fn take(&self, revision: u64) -> Option<Arc<T>> {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.as_ref().is_some_and(|(built_at, _)| *built_at == revision) {
            return guard.take().map(|(_, value)| value);
        }
        None
    }

    pub(super) fn get(&self, revision: u64, build: impl FnOnce() -> T) -> Arc<T> {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((built_at, value)) = guard.as_ref()
            && *built_at == revision
        {
            return value.clone();
        }
        let value = Arc::new(build());
        *guard = Some((revision, value.clone()));
        value
    }
}
