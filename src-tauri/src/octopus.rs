// Utility library for shared concurrency between JS and Rust.

use std::{collections::VecDeque, sync::Arc};

use atomic_refcell::AtomicRef;

use parking_lot::{Condvar, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub struct AtomicRefSome<'a, V> {
	inner: AtomicRef<'a, Option<V>>,
}
impl<V> std::ops::Deref for AtomicRefSome<'_, V> {
	type Target = V;
	fn deref(&self) -> &Self::Target {
		debug_assert!(self.inner.as_ref().is_some(), "Steam has not connected yet");
		self.inner.as_ref().unwrap()
	}
}
impl<'a, V> From<AtomicRef<'a, Option<V>>> for AtomicRefSome<'a, V> {
	fn from(inner: AtomicRef<'a, Option<V>>) -> Self {
		AtomicRefSome { inner }
	}
}
pub type RelaxedRwLockFn<V> = dyn FnOnce(&mut RwLockWriteGuard<'_, V>) + 'static + Send + Sync;

#[derive(derive_more::Deref, Clone)]
pub struct RelaxedRwLock<V: Send + Sync + 'static> {
	#[deref]
	inner: Arc<RwLock<V>>,
	queue: Arc<(Mutex<VecDeque<Box<RelaxedRwLockFn<V>>>>, Condvar)>,
}
impl<V: Send + Sync + 'static> RelaxedRwLock<V> {
	pub fn new(inner: V) -> Self {
		let inner = Arc::new(RwLock::new(inner));
		let queue: Arc<(Mutex<VecDeque<Box<RelaxedRwLockFn<V>>>>, Condvar)> = Arc::new((Mutex::new(VecDeque::new()), Condvar::new()));

		{
			let inner = inner.clone();
			let queue = queue.clone();
			std::thread::spawn(move || loop {
				let (mutex, cvar) = &*queue;
				{
					let mut guard = mutex.lock();
					if guard.is_empty() {
						cvar.wait(&mut guard);
					}
				}

				loop {
					{
						let mut queue = mutex.lock();
						if !queue.is_empty() {
							let dequeue = std::mem::take(&mut *queue);
							drop(queue);

							let mut inner = inner.write();
							for f in dequeue {
								f(&mut inner);
							}
						} else {
							break;
						}
					}
					sleep_ms!(25);
				}
			});
		}

		Self { inner, queue }
	}

	pub fn write<F>(&'static self, f: F)
	where
		F: FnOnce(&mut RwLockWriteGuard<'_, V>) + 'static + Send + Sync,
	{
		if let Some(mut lock) = self.inner.try_write() {
			f(&mut lock);
		} else {
			self.queue.0.lock().push_back(Box::new(f));
			self.queue.1.notify_all();
		}
	}

	pub fn write_sync(&'static self) -> RwLockWriteGuard<'static, V> {
		self.inner.write()
	}

	pub fn read_sync(&'static self) -> RwLockReadGuard<'static, V> {
		self.inner.read()
	}
}
impl<V: Send + Sync + 'static> Drop for RelaxedRwLock<V> {
	fn drop(&mut self) {
		debug_assert!(false, "A RelaxedRwLock should never be dropped");
	}
}
