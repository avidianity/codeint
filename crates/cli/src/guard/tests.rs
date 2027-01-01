use std::path::{Path, PathBuf};

use super::normalize_lexically;

#[test]
fn normalize_lexically_preserves_leading_parent_segments_and_clamps_at_root() {
    assert_eq!(
        normalize_lexically(Path::new("../src/app.ts")),
        PathBuf::from("../src/app.ts")
    );
    assert_eq!(
        normalize_lexically(Path::new("../../src/app.ts")),
        PathBuf::from("../../src/app.ts")
    );
    assert_eq!(
        normalize_lexically(Path::new("a/../../b/./c.ts")),
        PathBuf::from("../b/c.ts")
    );
    assert_eq!(
        normalize_lexically(Path::new("/../src/app.ts")),
        PathBuf::from("/src/app.ts")
    );
}
