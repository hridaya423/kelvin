use std::sync::{Arc, Mutex, PoisonError};

pub struct RevisionCache<T>(Mutex<Option<(u64, Arc<T>)>>);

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
    pub fn prepare(&self, revision: u64, build: impl FnOnce() -> T) {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.as_ref().is_some_and(|(built_at, _)| *built_at >= revision) {
            return;
        }
        *guard = Some((revision, Arc::new(build())));
    }

    pub(super) fn prepare_from(&self, revision: u64, build: impl FnOnce(Option<(u64, Arc<T>)>) -> Arc<T>) {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.as_ref().is_some_and(|(built_at, _)| *built_at >= revision) {
            return;
        }
        let previous = guard.take();
        *guard = Some((revision, build(previous)));
    }

    pub(super) fn get_from(&self, revision: u64, build: impl FnOnce(Option<(u64, Arc<T>)>) -> Arc<T>) -> Arc<T> {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((built_at, value)) = guard.as_ref()
            && *built_at == revision
        {
            return value.clone();
        }
        let previous = guard.take();
        let value = build(previous);
        *guard = Some((revision, value.clone()));
        value
    }

    pub(super) fn take(&self, revision: u64) -> Option<Arc<T>> {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.as_ref().is_some_and(|(built_at, _)| *built_at == revision) {
            return guard.take().map(|(_, value)| value);
        }
        None
    }

    pub fn get(&self, revision: u64, build: impl FnOnce() -> T) -> Arc<T> {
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

    pub fn peek(&self, revision: u64) -> Option<Arc<T>> {
        let guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        guard.as_ref().filter(|(built_at, _)| *built_at == revision).map(|(_, value)| value.clone())
    }

    pub fn put(&self, revision: u64, value: T) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((revision, Arc::new(value)));
    }
}
