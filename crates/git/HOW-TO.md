# How to read files from Git

## Read the working tree

```rust
use codeint_git::Repository;

let repository = Repository::discover(&folder)?;
let tree = repository.working_tree()?;
for path in tree.files() {
    let bytes = tree.read(path)?;
}
```

- `Repository::discover` finds the repository that contains the folder, at any depth, and fails on a bare repository.
- `root` is the root of the working tree; read the repository configuration file there.
- A `Snapshot` lists the files to measure, sorted by path, and the Git submodules, which codeint never measures.
- The working tree lists tracked files and untracked files that Git does not ignore.
  `Snapshot::files()` holds regular files only, while `Snapshot::symlinks()` maps repository-contained symbolic links (including files reached through directory symlinks) to their canonical target `RepoPath` in `files()`, and `Snapshot::symlink_diagnostics()` lists escaping, broken, or cyclic symbolic links.

## Create a scratch repository

```rust
let repository = Repository::init(&empty_folder)?;
```

- `Repository::init` runs `git init` in an existing folder through the library, with no `git` binary, and returns the repository.
- The working tree lists untracked files, so a scratch repository needs no commit before `working_tree`.

## Read the merge-base of a base ref

```rust
let merge_base = repository.merge_base_with_head("main")?;
let base = repository.commit(merge_base)?;
let bytes = base.read(&base.files()[0])?;
```

- `merge_base_with_head` resolves the base ref to a commit, as `git rev-parse` does, and returns its best merge-base with HEAD.
  It fails with `GitError::UnknownRef` that names the ref when the ref names no commit.
- `commit` lists files from Git objects and reads each blob on demand through a thread-safe repository handle.
  It never checks out the commit and never writes the index.
- Call `parallel_reader().thread_local()` in each worker thread to stream blobs without buffering the tree in memory.
  Call `blob_id(path)` to key caches on a commit file's blob object id:

```rust
let reader = base.parallel_reader();
let local = reader.thread_local();
let blob_id = local.blob_id(path);
let bytes = local.read(path)?;
```

- A commit `Snapshot` follows the same rules as the working tree: regular and executable files are in `files()`, repository-contained symbolic links resolve into `symlinks()`, escaping, broken, or cyclic links are recorded in `symlink_diagnostics()`, and submodules are listed in `submodules()`.
- Measure both `Snapshot` values with the same code; the caller never knows which kind it holds.
- Use `Snapshot::read_following_symlinks` or `Repository::read_working_tree_file_following_symlinks` when reading a specific repository-contained state or configuration file (such as `.codeint/ratchet.json`) across commits or the working tree; both run the same component-by-component symlink walker within repository containment (`SnapshotFileLookup::{Missing, File, OutsideRepository, BrokenSymlink, NotAFile}`) while leaving `Snapshot::files()` limited to regular files.
- Use `Repository::read_commit_file_following_symlinks_bounded` when the caller has a byte limit for a committed file.
  A committed blob over the limit returns `GitError::FileTooLarge` before its contents are read.
- `CommitId` displays as the full hexadecimal object id; use it to name the commit in a report or a cache key.

## Read the merge-base of two refs

```rust
let merge_base = repository.merge_base("main", "feature")?;
let head = repository.commit(repository.resolve("feature")?)?;
```

- `resolve` turns a ref into a `CommitId`, as `git rev-parse` does, and peels a tag to its commit.
  It fails with `GitError::UnknownRef` that names the ref when the ref names no commit.
- `merge_base` resolves both refs and returns their best merge-base; HEAD plays no part.
- Both `merge_base` and `merge_base_with_head` fail with `GitError::NoMergeBase` when the two sides share no commit; the error names both refs, and the head ref is `HEAD` for `merge_base_with_head`.

## Detect renames between two snapshots

```rust
use codeint_git::DEFAULT_RENAME_THRESHOLD;

let renames = head.detect_renames_from(&base, DEFAULT_RENAME_THRESHOLD)?;
if let Some(old_path) = renames.old_path_for(&new_path) {
    let _ = old_path;
}
```

- `Snapshot::detect_renames_from(&base, threshold)` detects exact and line-similarity renames in process with zero `git` subprocesses, working identically for working-tree and commit `Snapshot` values.
- `DEFAULT_RENAME_THRESHOLD` is `50`, `MAX_RENAME_THRESHOLD` is `100`, and `threshold == 0` returns an empty `RenameMap` without reading blobs.
- Exact non-empty byte matches pair first (preferring identical basenames deterministically), followed by byte-weighted line-chunk similarity matches for remaining non-binary text files above `threshold`.
- `RenameMap` stores a 1-to-1 bijection with `new_path_for`, `old_path_for`, `is_renamed_source`, `is_renamed_destination`, `iter`, and `as_string_map`.

## Compute changed line ranges between snapshots

```rust
use std::collections::BTreeSet;

let ranges = head.changed_line_ranges_from(&base, &BTreeSet::new())?;
```

- `Snapshot::changed_line_ranges_from` returns 1-indexed inclusive `LineRange { start, end }` hunks on the head side for every file that differs from `base`, skipping any path in `excluded_paths` (such as files shifted between a pull request head commit and a synthetic merge commit).
- Pure deletions emit no head-side ranges; newly added non-empty files emit one range covering `1..=line_count`.
- `matched_base_lines(base_bytes, head_bytes)` maps each 0-indexed head line to `Some(base_line)` (1-indexed) when unchanged or `None` when added, matching the exact Myers alignment of `changed_line_ranges`.

## Walk the main line of HEAD

```rust
use codeint_git::CommitRange;

let latest = repository.first_parent_history(CommitRange::Latest(20))?;
let since = repository.first_parent_history(CommitRange::CommittedSince { unix_seconds })?;
for HistoryCommit { commit, committed_at_unix_seconds } in latest {
    let snapshot = repository.commit(commit)?;
}
```

- `first_parent_history` follows the first parent of each commit from HEAD, so a merge commit is listed and the commits of the branch it merged are not.
- It returns the commits oldest first.
- `CommitRange::Latest` keeps at most that many commits; `CommitRange::CommittedSince` keeps commits whose committer time is at or after the Unix time, scanning up to 14 days earlier than the cutoff to tolerate out-of-order commit timestamps before stopping.
- In a shallow clone it stops at the shallow boundary instead of failing on a missing parent.
- It fails with `GitError::NoHistory` when HEAD names no commit yet, and with `GitError::History` when a commit object cannot be read.

## Cache a result per commit

```rust
use codeint_git::ResultCache;

let cache = ResultCache::in_folder(result_cache_folder);
let measurement = match cache.read(merge_base, &settings) {
    Some(cached) => cached,
    None => {
        let measured = measure(&repository.commit(merge_base)?);
        cache.write(merge_base, &settings, &measured)?;
        measured
    }
};
```

- Take the folder from the `result_cache` field of `Command::Diff` or `Command::Trend`; `None` means codeint runs without a cache.
- `settings` is any `Serialize` value that holds everything, other than the commit, that changes the result: the codeint version, each Plugin and its version, and the effective `Configuration`.
  A different value names a different entry.
- An entry is a JSON file named `codeint-result-{commit}-{SHA-1 of the settings}.json` that also stores the commit and the settings text.
  `read` returns the result only when both match.
- `read` returns `None` for a missing, unreadable, or unparsable entry, so the caller measures again and `write` replaces it.
  A cache hit refreshes the entry's modification time.
- `write` writes a temporary file in the same folder and renames it over the entry.
  A reader never sees a partial entry, and racing runs leave one whole entry.
  After writing, `write` applies the [result cache pruning policy](../../docs/reference.md#result-cache).
  Unprefixed legacy entries remain readable and are never pruned because other tools can use the same names.
- A `write` failure must not fail the run: report it on standard error and continue.
- The result type must read back exactly what it wrote; floating-point numbers round-trip because the git crate enables the `float_roundtrip` feature of serde_json.
