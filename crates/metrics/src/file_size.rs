use std::collections::BTreeMap;
use std::num::NonZeroU32;

use codeint_model::{Metric, Package, RepoPath, SourceSetModel};

use crate::finding_id::{FindingContext, FindingId, FindingIds};
use crate::line_share::{LineShare, line_shares_by_package};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSize {
    max_source_lines: NonZeroU32,
    source_lines: u64,
    excess_lines: u64,
    oversized_files: Vec<OversizedFile>,
}

impl FileSize {
    pub fn measure(model: &SourceSetModel, max_source_lines: NonZeroU32) -> FileSize {
        let mut ids = FindingIds::new(Metric::FileSize);
        let mut source_lines = 0u64;
        let mut excess_lines = 0u64;
        let mut oversized_files = Vec::new();
        let mut lines_by_path: BTreeMap<&RepoPath, u32> = BTreeMap::new();
        for file in &model.files {
            let entry = lines_by_path.entry(&file.path).or_insert(0);
            *entry = entry.saturating_add(file.model.source_lines);
        }
        for (path, lines) in lines_by_path {
            source_lines += u64::from(lines);
            let excess = lines.saturating_sub(max_source_lines.get());
            if excess == 0 {
                continue;
            }
            excess_lines += u64::from(excess);
            let (id, hashes) = ids.next_with_content_hash([path], []);
            oversized_files.push(OversizedFile {
                id,
                context: FindingContext::from_hashes(hashes),
                path: path.clone(),
                source_lines: lines,
                excess_lines: excess,
            });
        }
        oversized_files.sort_by(|left, right| {
            right
                .excess_lines
                .cmp(&left.excess_lines)
                .then_with(|| left.path.cmp(&right.path))
        });
        FileSize {
            max_source_lines,
            source_lines,
            excess_lines,
            oversized_files,
        }
    }

    pub fn max_source_lines(&self) -> NonZeroU32 {
        self.max_source_lines
    }

    pub fn source_lines(&self) -> u64 {
        self.source_lines
    }

    pub fn excess_lines(&self) -> u64 {
        self.excess_lines
    }

    pub fn ratio(&self) -> f64 {
        if self.source_lines == 0 {
            0.0
        } else {
            self.excess_lines as f64 / self.source_lines as f64
        }
    }

    pub fn oversized_files(&self) -> &[OversizedFile] {
        &self.oversized_files
    }

    pub fn excess_lines_by_file(&self) -> impl Iterator<Item = (&RepoPath, u64)> {
        let mut by_path: Vec<(&RepoPath, u64)> = self
            .oversized_files
            .iter()
            .map(|file| (&file.path, u64::from(file.excess_lines)))
            .collect();
        by_path.sort_by(|left, right| left.0.cmp(right.0));
        by_path.into_iter()
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, LineShare> {
        line_shares_by_package(model, self.excess_lines_by_file())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OversizedFile {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub source_lines: u32,
    pub excess_lines: u32,
}
