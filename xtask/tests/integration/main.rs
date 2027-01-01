mod agent_hook_guards;
mod hook_guard;
mod repository_checks;

pub(crate) fn map_in_parallel<T: Sync, R: Send>(
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let workers = std::thread::available_parallelism()
        .map_or(4, |count| count.get())
        .min(8)
        .min(items.len().max(1));
    let chunk_size = items.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk_size)
            .map(|chunk| {
                let work = &work;
                scope.spawn(move || chunk.iter().map(work).collect::<Vec<_>>())
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("worker thread"))
            .collect()
    })
}

pub(crate) fn run_in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    map_in_parallel(items, check);
}
