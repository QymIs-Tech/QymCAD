# qymcad-threads

Layer: 0 base

## Owns
Every thread the program starts and the one budget they compute under. It makes the pool of long-lived workers once at the start of the program from the thread count of the settings (`ThreadCount`, at least one), hands out a cheap handle to it (`ThreadBudget`) and closes it at the end. Through that handle it runs one task on a worker and answers it by a ticket polled once per frame, maps a list of items in parallel with the answers in item order (a panicked item answers alone, the others keep theirs), lends the free permits to the kernel's own pool and leases the whole budget to the kernel's parallel algorithms. It owns the ticket rule of a call (pending, done, late, abandoned, dropped), the numbering of calls in lanes and the judgement of whether an answer is still awaited or stale, and the long-lived named service threads that wait on the world (a watcher, a signal listener, an update check) and are stopped and joined by their owner. A thread computes only while it holds a permit; a nested map with no permit free runs on its caller. A function that needs anything parallel, a background task or a thread of its own comes here.

## Doors
- `THREAD_STACK` - the 8 MiB stack of every thread this crate starts, the main thread's on Linux and macOS and the window's on Windows by the link of the program
- `ThreadCount::new`, `ThreadCount::all_but_one`, `ThreadCount::ONE` - the number of threads the program may keep busy, from the settings or from the cores of the machine
- `ThreadPool::start`, `ThreadPool::budget`, `ThreadPool::close` - the pool made once, its handle handed down, the end of the program closing it
- `ThreadBudget::map` - THE scoped parallel map: `work(item)` for every item, the answers in the order of the items, an unwound item answering `ItemFailed::Panicked`
- `map_on` - the map of a list on the threads there are, the caller's own where none are given: light items cut into runs worth a thread, a run that unwound worked again on the caller
- `map_until`, `map_dealt`, `Handed` - the map of a list that may be let go between items, one by one, the heaviest first, or in short runs; counted as `map_counted`
- `map_counted` - `map_on` with the work its helpers counted taken over by the thread that asked, so a probe counts the same on any number of threads
- `ThreadBudget::map_lending` - the map of items that call the kernel: the permits its items leave free lent to the kernel's own pool while it runs
- `ThreadBudget::occt_share`, `ThreadBudget::try_whole`, `ThreadBudget::whole_within`, `Whole`, `WholeLease` - the size of the kernel's own pool and the lease of the whole budget its parallel algorithms run under, taken now or waited for a while (a build waits a frame of the view for it)
- `ThreadBudget::run` - one task on a worker of the pool, in the order tasks were started, answered by a `Ticket`
- `ThreadBudget::threads`, `ThreadBudget::usage` - the budget and how much of it is held and queued now
- `Ticket::try_take`, `Ticket::wait`, `Ticket::abandon`, `Ticket::is_late`, `Taken` - the asker's end of a call: polled without waiting, waited for with a bound, or dropped as stale
- `call`, `Reply::deliver`, `Reply::abandoned`, `Reply::went_late`, `IfLate`, `Delivered` - a ticket and its reply for work that runs on a thread of its own, not on the pool, under the same ticket rule
- `Numbers::next`, `CallNumber` - the rising number of each call one asker makes
- `Lane::take_same`, `Lane::keep`, `Asked`, `InLane` - one question asked again and again: at most one call awaited, and the input it was asked for
- `heard`, `Heard` - whether an answer is the one a lane awaits or a stale one to drop
- `service`, `ServiceName::new` - a long-lived named thread that holds no permit
- `ServiceStop::asked`, `ServiceStop::pause` - what a service body reads: whether its stop is asked, and a pause that wakes at once on a stop
- `ServiceHandle::stop_and_join`, `ServiceHandle::ended`, `ServiceEnd` - the owner's end of a service: ask its stop, wait for it within a bound, join it
- `StartRefused`, `Closed`, `ItemFailed` - why a pool or a service did not start, how a pool ended, why an item of a map has no answer; each says itself through `Said`

## Must not
- be bypassed: `std::thread::spawn`, `thread::Builder` and `thread::scope` appear nowhere else in the program, this crate starts every thread
- hold a global: the pool is an owned value
- depend on any crate above the base layer; it reads `qymcad-phrase` and the counter of work of `qymcad-math` only
- depend on egui, eframe, wgpu, `qymcad-words` or the kernel
- let a nested map wait for a permit: with none free the map runs on its caller
