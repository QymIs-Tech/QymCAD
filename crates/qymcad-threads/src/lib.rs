//! The one thread budget of the program.
//!
//! Every thread that computes for the program is counted against one number, the thread count of the settings
//! ([`ThreadCount`], at least one). [`ThreadPool::start`] makes the pool once, at the start of the program; the pool
//! owns that many long-lived workers and that many permits. [`ThreadBudget`] is the cheap handle to it that is handed
//! down: to the job runner, to the rebuild, to the solvers, to the kernel session.
//!
//! - [`ThreadBudget::run`] runs one task on a worker of the pool (a job: a rebuild, a load, a save) and answers by a
//!   [`Ticket`] polled once per frame. The ticket rule (a call awaited, late or abandoned) and the numbering of calls
//!   in lanes ([`Lane`], [`Numbers`]) are this crate's too: every asker of the program keeps it, the pool, the tool
//!   host and the plugin host.
//! - [`ThreadBudget::map`] is THE scoped parallel door: every parallel work of the program (rebuild waves, solver
//!   parts, kernel parcels, imports, recognition) maps its items through it instead of starting threads. The answers
//!   come back in the order of the items, and an item whose work unwound answers [`ItemFailed::Panicked`] while every
//!   other item keeps its answer.
//! - [`ThreadBudget::occt_share`] is the size the kernel's own pool is set to, and [`ThreadBudget::try_whole`]
//!   is the lease under which the kernel may turn its own parallel algorithms on.
//! - [`ThreadBudget::map_lending`] is the map of items that call the kernel (the parcels of a rebuild's wave): with
//!   nothing else computing it takes every permit and lends what its items leave free to the kernel's pool, which
//!   every item's kernel calls then share.
//!
//! The rule held: a thread computes only while it holds a permit, and there are as many permits as the budget. A
//! worker takes one before it takes a task; a map takes as many as are free, never waiting for one, and starts that
//! many helpers beside the calling thread, which works on its own items itself. So nested maps never deadlock (an inner
//! map with no permit free runs on its caller) and never run more busy threads than the budget - but for a lending map,
//! whose items each work beside the kernel's pool: the budget plus its items less one, at most.
//!
//! The one computing thread outside the budget is the window's own: it is always there, it computes its own items of a
//! map it calls, and it never waits for a permit, so a long rebuild holding every permit cannot freeze the window. The
//! busiest the program can be is therefore the budget plus the window's thread, and the window's thread computes only
//! what the person is waiting for in that frame.
//!
//! [`service`] is the other door: a long-lived named thread that waits on the world (the resource watcher, the update
//! check, the signal listener), holds no permit, asks for its stop through [`ServiceStop`] and is joined by its owner
//! through [`ServiceHandle::stop_and_join`]. It computes only the little it does when it wakes.
//!
//! **No `std::thread::spawn` anywhere else in the program.** This crate is the only place a thread is started: the
//! workers of the pool, the scoped helpers of a map, and the threads of [`service`]. A scoped helper is a thread
//! started under a permit for the length of one map, because a closure borrowing the caller's data cannot be handed to
//! a long-lived worker without `unsafe`, and `unsafe` is not allowed outside the kernel bridge; measured, a thread
//! starts in about 20 us, so an item should be worth that (a caller with light items batches them into chunks and maps
//! the chunks).
//!
//! There are no globals: the pool is an owned value, and the program ends by [`ThreadPool::close`], which waits for
//! the workers, so no thread is left inside the kernel when its static destructors run.

mod count;
mod lane;
mod map;
mod permits;
mod pool;
mod said;
mod service;
mod stack;
mod ticket;
mod whole;

pub use count::ThreadCount;
pub use lane::{Asked, CallNumber, Heard, InLane, Lane, Numbers, heard};
pub use map::{Handed, ItemFailed, map_counted, map_dealt, map_on, map_until};
pub use pool::{Closed, StartRefused, ThreadBudget, ThreadPool, Usage};
pub use service::{Paused, ServiceEnd, ServiceHandle, ServiceName, ServiceStop, service};
pub use stack::THREAD_STACK;
pub use ticket::{Call, Delivered, IfLate, Reply, Taken, Ticket, call};
pub use whole::{Whole, WholeLease};
