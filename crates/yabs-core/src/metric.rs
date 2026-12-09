use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnavailReason {
    KernelUnexposed,
    UnsupportedPlatform,
    ReadFailed,
    InvalidData,
    CounterReset,
    InsufficientSamples,
    NoCpuQuota,
    InsufficientMemory,
    InsufficientDiskSpace,
    BudgetExceeded,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
pub enum Metric<T> {
    Measured(T),
    Unavailable(UnavailReason),
    PermissionDenied,
}

impl<T> Default for Metric<T> {
    fn default() -> Self {
        Self::Unavailable(UnavailReason::InsufficientSamples)
    }
}

impl<T> Metric<T> {
    pub fn value(self) -> Option<T> {
        match self {
            Self::Measured(value) => Some(value),
            _ => None,
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Metric<U> {
        self.and_then(|value| Metric::Measured(f(value)))
    }

    pub fn and_then<U>(self, f: impl FnOnce(T) -> Metric<U>) -> Metric<U> {
        match self {
            Self::Measured(value) => f(value),
            Self::Unavailable(reason) => Metric::Unavailable(reason),
            Self::PermissionDenied => Metric::PermissionDenied,
        }
    }
}

impl Metric<f64> {
    pub fn max(self, other: Self) -> Self {
        match (self, other) {
            (Self::Measured(a), Self::Measured(b)) => Self::Measured(a.max(b)),
            (Self::Measured(_), _) => self,
            (_, Self::Measured(_)) => other,
            (Self::PermissionDenied, _) | (_, Self::PermissionDenied) => Self::PermissionDenied,
            (Self::Unavailable(UnavailReason::InsufficientSamples), _) => other,
            _ => self,
        }
    }
}

// Reports before schema 1 used untagged scalars and null. Their zero cannot
// distinguish a successful observation from a missing counter.
pub fn deserialize_legacy_metric<'de, D, T>(deserializer: D) -> Result<Metric<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default + PartialEq,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input<T> {
        Tagged(Metric<T>),
        Legacy(Option<T>),
    }
    Ok(match Input::deserialize(deserializer)? {
        Input::Tagged(metric) => metric,
        Input::Legacy(Some(value)) if value != T::default() => Metric::Measured(value),
        Input::Legacy(_) => Metric::Unavailable(UnavailReason::InvalidData),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Deserialize)]
    struct LegacyCompatible {
        #[serde(deserialize_with = "deserialize_legacy_metric")]
        value: Metric<f64>,
    }

    #[test]
    fn explicit_zero_does_not_turn_into_legacy_missing_observation() {
        let inputs = [
            (
                json!({"state": "measured", "value": 0.0}),
                Metric::Measured(0.0),
            ),
            (
                json!({"state": "unavailable", "value": "kernel_unexposed"}),
                Metric::Unavailable(UnavailReason::KernelUnexposed),
            ),
            (
                json!({"state": "permission_denied"}),
                Metric::PermissionDenied,
            ),
        ];
        for (json, metric) in inputs {
            assert_eq!(serde_json::to_value(metric).unwrap(), json);
            let parsed: LegacyCompatible =
                serde_json::from_value(serde_json::json!({"value": json})).unwrap();
            assert_eq!(parsed.value, metric);
        }
        let old: LegacyCompatible = serde_json::from_value(json!({"value": 0})).unwrap();
        assert_eq!(old.value, Metric::Unavailable(UnavailReason::InvalidData));
    }
}
