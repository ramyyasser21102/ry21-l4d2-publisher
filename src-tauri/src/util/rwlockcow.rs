use parking_lot::MappedRwLockReadGuard;
use RwLockCow::*;

pub enum RwLockCow<'a, B: ?Sized + 'a> {
	/// Locked data.
	Locked(MappedRwLockReadGuard<'a, B>),

	/// Borrowed data.
	Borrowed(&'a B),
}
impl<B: ?Sized> std::ops::Deref for RwLockCow<'_, B> {
	type Target = B;

	fn deref(&self) -> &B {
		match *self {
			Borrowed(borrowed) => borrowed,
			Locked(ref locked) => locked,
		}
	}
}
