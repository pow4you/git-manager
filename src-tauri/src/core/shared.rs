//! What the services remember for as long as the app runs, in one place instead of in
//! process-wide statics (backend rework, step 3): caches, locks and the ids of what is running.
//!
//! A service declares its own struct (`#[derive(Default)]`, private to it) and reaches it with
//! [`RepoCtx::shared`](crate::core::repo_ctx::RepoCtx::shared); it is made the first time. Every
//! context of the app hands out the same one, whatever its repository, and a test's contexts
//! have their own.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// One value per type, made when first asked for. Clones share the values.
#[derive(Clone, Default)]
pub struct Shared {
    values: Arc<Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>>,
}

impl Shared {
    /// The value of type `T`.
    pub fn get<T: Default + Send + Sync + 'static>(&self) -> Arc<T> {
        self.values
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Arc::new(T::default()))
            .clone()
            .downcast()
            .expect("the entry of a type holds a value of that type")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Names(Mutex<Vec<&'static str>>);

    #[test]
    fn clones_share_one_value_per_type() {
        let app = Shared::default();
        let clone = app.clone();
        app.get::<Names>().0.lock().unwrap().push("a");
        assert_eq!(*clone.get::<Names>().0.lock().unwrap(), vec!["a"]);
        assert_eq!(*clone.get::<Mutex<u8>>().lock().unwrap(), 0);
        assert!(
            Shared::default()
                .get::<Names>()
                .0
                .lock()
                .unwrap()
                .is_empty()
        );
    }
}
