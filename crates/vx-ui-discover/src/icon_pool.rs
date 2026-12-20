//! Runs the Discover card icon jobs on a few threads at once, so one slow picture does not hold up the rest of the page.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Icon fetches that run at once. A fetch can take up to 8 s, so a few in parallel fill a page of cards quickly
/// without opening a flood of connections.
pub const ICON_WORKERS: usize = 8;

/// Runs `work` once for each job on up to `workers` threads. Jobs start in the order given, so the ones that need
/// no network should come first. Threads are detached: the handles are returned for callers that want to wait.
pub fn run_jobs<J: Send + 'static>(
    jobs: Vec<J>,
    workers: usize,
    work: impl Fn(J) + Send + Sync + 'static,
) -> Vec<JoinHandle<()>> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let count = workers.clamp(1, jobs.len());
    let queue = Arc::new(Mutex::new(VecDeque::from(jobs)));
    let work = Arc::new(work);
    (0..count)
        .filter_map(|n| {
            let (queue, work) = (queue.clone(), work.clone());
            std::thread::Builder::new()
                .name(format!("vx-discover-icons-{n}"))
                .spawn(move || loop {
                    // The guard is dropped at the end of this statement, so the lock is not held while `work` runs.
                    let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                    match next {
                        Some(job) => work(job),
                        None => break,
                    }
                })
                .ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn every_job_runs_once_and_no_more_than_the_worker_count_run_at_a_time() {
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Mutex::new(Vec::new()));
        let (a, p, d) = (active.clone(), peak.clone(), done.clone());
        let handles = run_jobs((0..40).collect::<Vec<usize>>(), 4, move |job| {
            let now = a.fetch_add(1, Ordering::SeqCst) + 1;
            p.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            a.fetch_sub(1, Ordering::SeqCst);
            d.lock().unwrap().push(job);
        });
        for h in handles {
            h.join().unwrap();
        }
        let mut seen = done.lock().unwrap().clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..40).collect::<Vec<usize>>());
        assert!(peak.load(Ordering::SeqCst) <= 4, "more than 4 at once");
        assert!(
            peak.load(Ordering::SeqCst) > 1,
            "jobs did not run in parallel"
        );
    }

    #[test]
    fn one_worker_runs_the_jobs_in_the_order_given() {
        let done = Arc::new(Mutex::new(Vec::new()));
        let d = done.clone();
        for h in run_jobs(vec!["hit-a", "hit-b", "miss-c"], 1, move |job| {
            d.lock().unwrap().push(job)
        }) {
            h.join().unwrap();
        }
        assert_eq!(*done.lock().unwrap(), ["hit-a", "hit-b", "miss-c"]);
    }

    #[test]
    fn no_jobs_starts_no_threads() {
        assert!(run_jobs(Vec::<u8>::new(), ICON_WORKERS, |_| {}).is_empty());
    }
}
