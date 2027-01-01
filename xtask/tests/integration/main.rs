mod agent_hook_guards;
mod hook_guard;
mod repository_checks;

pub(crate) fn map_chunks_in_parallel<T: Sync, R: Send>(
    items: &[T],
    max_workers: usize,
    work: impl Fn(&[T]) -> Vec<R> + Sync,
) -> Vec<R> {
    if items.is_empty() {
        return Vec::new();
    }
    let workers = std::thread::available_parallelism()
        .map_or(4, |count| count.get())
        .min(max_workers)
        .min(items.len().max(1));
    if workers <= 1 {
        return work(items);
    }
    let chunk_size = items.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk_size)
            .map(|chunk| {
                let work = &work;
                scope.spawn(move || work(chunk))
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("worker thread"))
            .collect()
    })
}

pub(crate) fn map_in_parallel<T: Sync, R: Send>(
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    map_chunks_in_parallel(items, 8, |chunk| chunk.iter().map(&work).collect())
}

pub(crate) fn run_in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    map_in_parallel(items, check);
}
