use std::collections::{BTreeMap, BTreeSet};

pub use codeint_model::NewFindingsRule;
use codeint_model::{Metric, SourceSet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diff_checks::DiffCheckRule;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(transparent)]
pub struct RatioRise(f64);

impl<'de> Deserialize<'de> for RatioRise {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<RatioRise, D::Error> {
        let value = f64::deserialize(deserializer)?;
        Ok(RatioRise(if value == 0.0 { 0.0 } else { value }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegressionLimit {
    pub ratio_rise: RatioRise,
    pub new_findings: NewFindingsRule,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LanguageRegressionLimits {
    every_source_set: Vec<(String, RegressionLimitSetting)>,
    one_source_set: Vec<(SourceSet, String, RegressionLimitSetting)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegressionLimits {
    per_file: bool,
    top: LanguageRegressionLimits,
    languages: BTreeMap<String, LanguageRegressionLimits>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegressionLimitSetting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest rise of the ratio, from 0 to 1, as the report shows it, rounded to 4 decimal places. A rise equal to the limit passes."
    )]
    ratio_rise: Option<RatioRise>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "NewFindingsRule",
        description = "When new Findings or a numerator rise fail: any_new_finding fails on any new Finding or numerator rise; numerator_rise fails whenever the numerator rises (rounded to 4 decimal places), so a Finding that only moves passes; numerator_rise_with_new_findings is a deprecated alias for numerator_rise; never lets new Findings and numerator rises pass, so that with ratio_rise 1 this Metric never makes a Regression here."
    )]
    new_findings: Option<NewFindingsRule>,
}

impl RatioRise {
    pub const DEFAULT: RatioRise = RatioRise(0.01);

    pub fn ratio(self) -> f64 {
        if self.0 == 0.0 { 0.0 } else { self.0 }
    }

    pub fn admits(self, displayed_rise: f64) -> bool {
        displayed_rise <= self.0
    }
}

impl RegressionLimit {
    pub const DEFAULT: RegressionLimit = RegressionLimit {
        ratio_rise: RatioRise::DEFAULT,
        new_findings: NewFindingsRule::NumeratorRise,
    };

    pub const DEFAULT_FOR_IMPORT_CYCLES: RegressionLimit = RegressionLimit {
        ratio_rise: RatioRise::DEFAULT,
        new_findings: NewFindingsRule::AnyNewFinding,
    };

    pub const fn default_for(metric: Metric) -> RegressionLimit {
        RegressionLimit {
            ratio_rise: RatioRise::DEFAULT,
            new_findings: metric.default_new_findings_rule(),
        }
    }

    fn default_for_key(metric_key: &str) -> RegressionLimit {
        if let Some(metric) = Metric::from_key(metric_key) {
            return RegressionLimit::default_for(metric);
        }
        if DiffCheckRule::from_key(metric_key).is_some() {
            return RegressionLimit::DEFAULT_FOR_IMPORT_CYCLES;
        }
        RegressionLimit::DEFAULT
    }
}

impl RegressionLimitSetting {
    pub(crate) fn is_unset(&self) -> bool {
        self.ratio_rise.is_none() && self.new_findings.is_none()
    }
}

impl LanguageRegressionLimits {
    pub(crate) fn new(
        every_source_set: Vec<(String, RegressionLimitSetting)>,
        one_source_set: Vec<(SourceSet, String, RegressionLimitSetting)>,
    ) -> LanguageRegressionLimits {
        LanguageRegressionLimits {
            every_source_set,
            one_source_set,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.every_source_set.is_empty() && self.one_source_set.is_empty()
    }

    pub fn limit_for_key(
        &self,
        source_set: SourceSet,
        metric_key: &str,
    ) -> Option<RegressionLimit> {
        self.resolved_limit_for_key(source_set, metric_key)
            .map(|resolved| resolved.limit)
    }

    pub(crate) fn resolved_limit_for_key(
        &self,
        source_set: SourceSet,
        metric_key: &str,
    ) -> Option<ResolvedRegressionLimit> {
        let for_every_source_set = self
            .every_source_set
            .iter()
            .find(|(set_for, _)| set_for == metric_key)
            .map(|(_, setting)| *setting);
        let for_this_source_set = self
            .one_source_set
            .iter()
            .find(|(set_in, set_for, _)| *set_in == source_set && set_for == metric_key)
            .map(|(_, _, setting)| *setting);
        if for_every_source_set.is_none() && for_this_source_set.is_none() {
            return None;
        }
        Some(resolve_settings(
            metric_key,
            for_every_source_set,
            for_this_source_set,
        ))
    }

    pub fn limit_for_dependency(&self, metric_key: &str) -> Option<RegressionLimit> {
        self.resolved_limit_for_dependency(metric_key)
            .map(|resolved| resolved.limit)
    }

    pub(crate) fn resolved_limit_for_dependency(
        &self,
        metric_key: &str,
    ) -> Option<ResolvedRegressionLimit> {
        let for_metric = self
            .every_source_set
            .iter()
            .find(|(set_for, _)| set_for == metric_key)
            .map(|(_, setting)| *setting)?;
        Some(resolve_settings(metric_key, Some(for_metric), None))
    }

    pub(crate) fn metric_keys(&self) -> impl Iterator<Item = (Option<SourceSet>, &str)> {
        self.every_source_set
            .iter()
            .map(|(metric, _)| (None, metric.as_str()))
            .chain(
                self.one_source_set
                    .iter()
                    .map(|(source_set, metric, _)| (Some(*source_set), metric.as_str())),
            )
    }
}

fn resolve_settings(
    metric_key: &str,
    for_every_source_set: Option<RegressionLimitSetting>,
    for_this_source_set: Option<RegressionLimitSetting>,
) -> ResolvedRegressionLimit {
    let base = RegressionLimit::default_for_key(metric_key);
    let ratio_rise_override = for_this_source_set
        .and_then(|setting| setting.ratio_rise)
        .or_else(|| for_every_source_set.and_then(|setting| setting.ratio_rise));
    let new_findings_override = for_this_source_set
        .and_then(|setting| setting.new_findings)
        .or_else(|| for_every_source_set.and_then(|setting| setting.new_findings));
    ResolvedRegressionLimit {
        limit: RegressionLimit {
            ratio_rise: ratio_rise_override.unwrap_or(base.ratio_rise),
            new_findings: new_findings_override.unwrap_or(base.new_findings),
        },
        ratio_rise_from_file: ratio_rise_override.is_some(),
        new_findings_from_file: new_findings_override.is_some(),
    }
}

impl RegressionLimits {
    pub(crate) fn new(
        per_file: bool,
        every_source_set: Vec<(String, RegressionLimitSetting)>,
        one_source_set: Vec<(SourceSet, String, RegressionLimitSetting)>,
        languages: BTreeMap<String, LanguageRegressionLimits>,
    ) -> RegressionLimits {
        RegressionLimits {
            per_file,
            top: LanguageRegressionLimits::new(every_source_set, one_source_set),
            languages,
        }
    }

    pub fn per_file(&self) -> bool {
        self.per_file
    }

    pub fn with_per_file(mut self, per_file: bool) -> RegressionLimits {
        self.per_file = per_file;
        self
    }

    pub fn language_dependency_limit(
        &self,
        language: &str,
        metric_key: &str,
    ) -> Option<RegressionLimit> {
        self.language_limits(language)?
            .limit_for_dependency(metric_key)
    }

    pub fn language_limit(
        &self,
        language: &str,
        source_set: SourceSet,
        metric: Metric,
    ) -> Option<RegressionLimit> {
        self.language_limits(language)?
            .limit_for_key(source_set, metric.key())
    }

    pub fn language_limits(&self, language: &str) -> Option<&LanguageRegressionLimits> {
        self.languages.get(language)
    }

    pub fn language_names(&self) -> impl Iterator<Item = &str> {
        self.languages.keys().map(String::as_str)
    }

    pub fn has_language_limits(&self) -> bool {
        !self.languages.is_empty() && self.languages.values().any(|limits| !limits.is_empty())
    }

    pub fn limit(&self, source_set: SourceSet, metric: Metric) -> RegressionLimit {
        self.limit_for_key(source_set, metric.key())
    }

    pub fn limit_for_key(&self, source_set: SourceSet, metric_key: &str) -> RegressionLimit {
        self.resolved_limit_for_key(source_set, metric_key).limit
    }

    pub(crate) fn resolved_limit_for_key(
        &self,
        source_set: SourceSet,
        metric_key: &str,
    ) -> ResolvedRegressionLimit {
        self.top
            .resolved_limit_for_key(source_set, metric_key)
            .unwrap_or_else(|| resolve_settings(metric_key, None, None))
    }

    pub(crate) fn extra_metric_keys(&self) -> Vec<String> {
        let mut keys = BTreeSet::new();
        for (_, key) in self.metric_keys() {
            if Metric::from_key(key).is_none() && DiffCheckRule::from_key(key).is_none() {
                keys.insert(key.to_owned());
            }
        }
        keys.into_iter().collect()
    }

    pub fn limit_for_diff_check(&self, rule: DiffCheckRule) -> RegressionLimit {
        self.resolved_limit_for_dependency(rule.key()).limit
    }

    pub fn limit_for_dependency(&self, metric_key: &str) -> RegressionLimit {
        self.resolved_limit_for_dependency(metric_key).limit
    }

    pub(crate) fn resolved_limit_for_dependency(
        &self,
        metric_key: &str,
    ) -> ResolvedRegressionLimit {
        self.top
            .resolved_limit_for_dependency(metric_key)
            .unwrap_or_else(|| resolve_settings(metric_key, None, None))
    }

    pub(crate) fn metric_keys(&self) -> impl Iterator<Item = (Option<SourceSet>, &str)> {
        self.top.metric_keys()
    }

    pub(crate) fn language_metric_keys(
        &self,
    ) -> impl Iterator<Item = (&str, Option<SourceSet>, &str)> {
        self.languages.iter().flat_map(|(language, limits)| {
            limits
                .metric_keys()
                .map(move |(source_set, metric)| (language.as_str(), source_set, metric))
        })
    }

    pub(crate) fn languages(&self) -> &BTreeMap<String, LanguageRegressionLimits> {
        &self.languages
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ResolvedRegressionLimit {
    pub(crate) limit: RegressionLimit,
    pub(crate) ratio_rise_from_file: bool,
    pub(crate) new_findings_from_file: bool,
}
