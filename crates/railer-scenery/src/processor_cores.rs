//! Which processor cores the game uses. It never asks for the efficiency cores, which are for programs in
//! the background. Loading takes several cores for seconds: its threads go last and leave whole
//! performance cores free, so that the other programs, such as a video player, do not freeze.

use std::collections::BTreeSet;
use std::panic;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Performance cores left free, on a processor that has at least twice as many.
const SPARE_CORES: usize = 2;
/// Left free when the cores are not known, but never more than half of them.
const SPARE_THREADS: usize = 4;

/// What runs one thread: a core has two of them with hyper-threading.
#[derive(Clone, Copy)]
struct LogicalProcessor {
    identifier: u32,
    /// Group of processors, then place in it.
    core: (u16, u8),
    /// The highest is that of the performance cores.
    efficiency_class: u8,
}

/// For the whole game, at its start.
pub fn use_performance_cores() {
    let all = system::logical_processors();
    let performance = performance_processors(&all);
    if performance.len() < all.len() {
        let identifiers: Vec<u32> = performance.iter().map(|it| it.identifier).collect();
        system::keep_process_on(&identifiers);
    }
}

/// How many threads can load at the same time.
pub fn loading_thread_count() -> usize {
    match loading_processors().len() {
        0 => thread::available_parallelism().map_or(1, |count| {
            let count = count.get();
            (count - SPARE_THREADS.min(count / 2)).max(1)
        }),
        count => count,
    }
}

/// For a thread that prepares data: the frames of the game and the other programs go first.
pub fn give_way() {
    system::lower_priority();
    let processors = loading_processors();
    if !processors.is_empty() {
        system::stay_on(processors);
    }
}

/// The results are in the order of the items. For work that takes milliseconds or more per item, away
/// from the thread of the frames: this one waits for the end.
pub fn map_in_parallel<Item: Sync, Output: Send>(
    items: &[Item],
    work: impl Fn(&Item) -> Output + Sync,
) -> Vec<Output> {
    let next_index = AtomicUsize::new(0);
    let thread_count = loading_thread_count().min(items.len());
    let mut outputs: Vec<(usize, Output)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..thread_count)
            .map(|_| {
                scope.spawn(|| {
                    give_way();
                    let mut outputs = Vec::new();
                    loop {
                        let index = next_index.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            return outputs;
                        };
                        outputs.push((index, work(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| panic::resume_unwind(panic))
            })
            .collect()
    });
    outputs.sort_unstable_by_key(|(index, _)| *index);
    outputs.into_iter().map(|(_, output)| output).collect()
}

/// Empty when they are not known: Windows then chooses.
fn loading_processors() -> &'static [u32] {
    static PROCESSORS: OnceLock<Vec<u32>> = OnceLock::new();
    PROCESSORS.get_or_init(|| choose_loading_processors(&system::logical_processors()))
}

fn performance_processors(all: &[LogicalProcessor]) -> Vec<LogicalProcessor> {
    let highest_class = all.iter().map(|it| it.efficiency_class).max();
    all.iter()
        .filter(|it| Some(it.efficiency_class) == highest_class)
        .copied()
        .collect()
}

fn choose_loading_processors(all: &[LogicalProcessor]) -> Vec<u32> {
    let performance = performance_processors(all);
    let cores: BTreeSet<_> = performance.iter().map(|it| it.core).collect();
    let spare_count = SPARE_CORES.min(cores.len() / 2);
    let spare_cores: BTreeSet<_> = cores.into_iter().take(spare_count).collect();
    performance
        .iter()
        .filter(|it| !spare_cores.contains(&it.core))
        .map(|it| it.identifier)
        .collect()
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    use super::LogicalProcessor;

    // Windows raises the program in front by two: one step lower would still pass before the others.
    const THREAD_PRIORITY_LOWEST: i32 = -2;
    /// Of a SYSTEM_CPU_SET_INFORMATION, which starts with its own size.
    const LEAST_RECORD_SIZE: usize = 24;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn GetCurrentProcess() -> *mut c_void;
        safe fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
        fn SetThreadSelectedCpuSets(
            thread: *mut c_void,
            identifiers: *const u32,
            count: u32,
        ) -> i32;
        fn SetProcessDefaultCpuSets(
            process: *mut c_void,
            identifiers: *const u32,
            count: u32,
        ) -> i32;
        fn GetSystemCpuSetInformation(
            information: *mut u8,
            size: u32,
            needed_size: *mut u32,
            process: *mut c_void,
            flags: u32,
        ) -> i32;
    }

    pub fn lower_priority() {
        // SAFETY: the handle is that of the running thread, always valid. A failure only leaves the
        // usual priority.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
    }

    pub fn stay_on(identifiers: &[u32]) {
        // SAFETY: the pointer and the count are those of the slice, which is only read during the call.
        // A failure only leaves the choice to Windows.
        unsafe {
            SetThreadSelectedCpuSets(
                GetCurrentThread(),
                identifiers.as_ptr(),
                identifiers.len() as u32,
            )
        };
    }

    pub fn keep_process_on(identifiers: &[u32]) {
        // SAFETY: as in `stay_on`, for the running process.
        unsafe {
            SetProcessDefaultCpuSets(
                GetCurrentProcess(),
                identifiers.as_ptr(),
                identifiers.len() as u32,
            )
        };
    }

    /// Empty when Windows does not say.
    pub fn logical_processors() -> Vec<LogicalProcessor> {
        let mut size = 0;
        // SAFETY: with a size of zero, only the needed size is written.
        unsafe { GetSystemCpuSetInformation(null_mut(), 0, &mut size, null_mut(), 0) };
        let mut bytes = vec![0_u8; size as usize];
        // SAFETY: the buffer has the size that is given.
        let is_read = unsafe {
            GetSystemCpuSetInformation(bytes.as_mut_ptr(), size, &mut size, null_mut(), 0)
        };
        if is_read == 0 {
            return Vec::new();
        }
        bytes.truncate(size as usize);
        read_records(&bytes)
    }

    fn read_records(mut bytes: &[u8]) -> Vec<LogicalProcessor> {
        let mut processors = Vec::new();
        while bytes.len() >= LEAST_RECORD_SIZE {
            let number = |start: usize| {
                u32::from_le_bytes([
                    bytes[start],
                    bytes[start + 1],
                    bytes[start + 2],
                    bytes[start + 3],
                ])
            };
            let record_size = number(0) as usize;
            // Its type is zero for a processor.
            if number(4) == 0 {
                processors.push(LogicalProcessor {
                    identifier: number(8),
                    core: (u16::from_le_bytes([bytes[12], bytes[13]]), bytes[15]),
                    efficiency_class: bytes[18],
                });
            }
            if record_size < LEAST_RECORD_SIZE || record_size > bytes.len() {
                break;
            }
            bytes = &bytes[record_size..];
        }
        processors
    }
}

#[cfg(not(windows))]
mod system {
    /// On Linux, each thread has its own priority, from -20, the first ones served, to 19.
    #[cfg(target_os = "linux")]
    pub fn lower_priority() {
        const PRIO_PROCESS: i32 = 0;
        const CALLING_THREAD: u32 = 0;
        const LOW_PRIORITY: i32 = 10;
        unsafe extern "C" {
            safe fn setpriority(which: i32, who: u32, priority: i32) -> i32;
        }
        // A failure only leaves the usual priority.
        setpriority(PRIO_PROCESS, CALLING_THREAD, LOW_PRIORITY);
    }

    #[cfg(not(target_os = "linux"))]
    pub fn lower_priority() {}

    pub fn stay_on(_identifiers: &[u32]) {}

    pub fn keep_process_on(_identifiers: &[u32]) {}

    pub fn logical_processors() -> Vec<super::LogicalProcessor> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn processors(cores: &[(u8, u32)]) -> Vec<LogicalProcessor> {
        let mut all = Vec::new();
        for (core, &(efficiency_class, thread_count)) in cores.iter().enumerate() {
            for _ in 0..thread_count {
                all.push(LogicalProcessor {
                    identifier: 256 + all.len() as u32,
                    core: (0, core as u8),
                    efficiency_class,
                });
            }
        }
        all
    }

    #[test]
    fn whole_performance_cores_are_left_free() {
        // 8 performance cores with two threads each, then 4 efficiency cores.
        let hybrid = processors(&[[(1, 2); 8].as_slice(), &[(0, 1); 4]].concat());
        assert_eq!(
            choose_loading_processors(&hybrid),
            (260..272).collect::<Vec<u32>>()
        );
        assert_eq!(
            choose_loading_processors(&processors(&[(0, 2); 6])).len(),
            8
        );
        assert_eq!(
            choose_loading_processors(&processors(&[(0, 1); 2])).len(),
            1
        );
        assert_eq!(choose_loading_processors(&processors(&[(0, 2)])).len(), 2);
        assert!(choose_loading_processors(&[]).is_empty());
    }

    #[test]
    fn parallel_results_keep_the_order_of_the_items() {
        let items: Vec<u64> = (0..1000).collect();
        let doubled = map_in_parallel(&items, |item| item * 2);
        assert!(
            doubled
                .iter()
                .zip(&items)
                .all(|(output, item)| *output == item * 2)
        );
        assert!(map_in_parallel(&[] as &[u64], |item| *item).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn windows_gives_the_processors_of_this_computer() {
        let count = system::logical_processors().len();
        assert!(count >= thread::available_parallelism().map_or(1, usize::from));
        assert!((1..=count).contains(&loading_thread_count()));
    }
}
