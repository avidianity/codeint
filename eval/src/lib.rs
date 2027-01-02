#![forbid(unsafe_code)]

mod audit;
mod cases;
mod ceilings;
mod command;
mod corpus;
mod error;
mod fact_score;
mod facts;
mod lowering;
mod machine;
mod measure;
mod oracle;
mod recall;
mod report;
mod result;
mod review;
mod run;
mod scratch;
mod stats;
mod summary;

pub use audit::{AuditCategory, AuditSample, MAX_ITEMS_PER_REPOSITORY};
pub use ceilings::Ceilings;
pub use command::{DEFAULT_DOWNLOAD_ATTEMPTS, DEFAULT_DOWNLOAD_RETRY_WAIT_MS, RetryPolicy};
pub use corpus::{CaseStudy, Corpus, CorpusEntry, FactCase, SizeBucket, load_corpus};
pub use error::EvaluationError;
pub use fact_score::{CaseTally, FactScore};
pub use facts::{Fact, FactSet};
pub use recall::{LanguageRecall, PRECISION_BAR, RECALL_BAR, RecallCount};
pub use result::{EvaluationResult, OracleStatus};
pub use review::{
    AuditReview, CategoryReview, Judgement, Verdict, VerdictFile, load_verdicts, validate_verdicts,
};
pub use run::{EvaluationConfig, apply_verdicts_to_summary, run_evaluation};
pub use scratch::{StaleSweep, sweep_stale_scratch_folders};
pub use stats::Distribution;
pub use summary::{
    CaseSnapshot, CaseStudyResult, EvaluationSummary, LanguageSummary, MachineProfile,
    MetricCalibration, MetricReading, OracleReport, PanelMetric, PanelSummary, PerformanceSummary,
    RepositoryResult, StatementParseSummary,
};
