use std::path::{Path, PathBuf};

mod ceilings;
mod corpus;
mod corpus_eval_workflow;
mod csharp_oracle;
mod doc_accuracy;
mod download_retries;
mod fact_scores;
mod go_oracle;
mod php_oracle;
mod powershell_oracle;
mod python_oracle;
mod runner_options;
mod scratch_guard;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("eval crate lives in workspace root")
        .to_path_buf()
}
