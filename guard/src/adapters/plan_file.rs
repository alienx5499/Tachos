//! Loads the plan written before the experiment started, and rejects one that cannot be followed.

use crate::domain::plan::{Plan, problem};

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("cannot read plan file {0}: {1}")]
    Read(String, std::io::Error),
    #[error("plan file is not valid: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("plan is inconsistent: {0}")]
    Invalid(&'static str),
}

pub fn parse_plan(text: &str) -> Result<Plan, PlanError> {
    let plan: Plan = serde_json::from_str(text)?;
    match problem(&plan) {
        Some(why) => Err(PlanError::Invalid(why)),
        None => Ok(plan),
    }
}

pub fn read_plan(path: &str) -> Result<Plan, PlanError> {
    let text = std::fs::read_to_string(path).map_err(|e| PlanError::Read(path.into(), e))?;
    parse_plan(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"hypothesis":"h","flag":"f","environment_key":"k","environment_label":"production","control":"control",
        "variants":["control","ssr"],"weights":[50,50],"min_per_arm":280,"start_at":"2026-11-26T03:00:00Z",
        "stop_at":"2026-11-29T09:00:00Z","guardrail_p75_regression_ms":500}"#;

    #[test]
    fn parses_a_valid_plan() {
        assert_eq!(parse_plan(GOOD).unwrap().min_per_arm, 280);
    }

    #[test]
    fn rejects_a_control_outside_the_variants() {
        let bad = GOOD.replace(r#""control":"control""#, r#""control":"other""#);
        assert!(matches!(parse_plan(&bad), Err(PlanError::Invalid(_))));
    }

    #[test]
    fn rejects_mismatched_weights() {
        let bad = GOOD.replace("[50,50]", "[100]");
        assert!(matches!(parse_plan(&bad), Err(PlanError::Invalid(_))));
    }
}
