//! The branch and checkpoint tools.
use super::*;
use crate::work::{BranchParams, CheckpointParams};

#[tokio::test]
async fn a_branch_is_set_and_cleared_and_never_carries_a_path() {
    let (t, log) = mock(None).await;
    t.set_issue_branch(Parameters(BranchParams {
        issue: "ENG-1".into(),
        branch: "fix/login".into(),
        status: Some("pushed".into()),
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("PUT", "/api/v1/issues/ENG-1/branch")
    );
    assert_eq!(r.body, json!({"branch": "fix/login", "status": "pushed"}));
    t.set_issue_branch(Parameters(BranchParams {
        issue: "ENG-1".into(),
        clear: true,
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("DELETE", "/api/v1/issues/ENG-1/branch")
    );
    // A local path is not a parameter: the call is refused before anything is sent.
    let with_path: Result<BranchParams, _> =
        serde_json::from_value(json!({"issue": "ENG-1", "branch": "b", "path": "/Users/x/w"}));
    assert!(with_path.is_err());
}

#[tokio::test]
async fn a_checkpoint_sends_only_what_was_said_and_is_cleared() {
    let (t, log) = mock(None).await;
    t.set_issue_checkpoint(Parameters(CheckpointParams {
        issue: "ENG-1".into(),
        step: Some("tests".into()),
        next: Some(String::new()),
        ..Default::default()
    }))
    .await
    .unwrap();
    let r = last(&log);
    assert_eq!(
        (r.method.as_str(), r.path.as_str()),
        ("PUT", "/api/v1/issues/ENG-1/checkpoint")
    );
    assert_eq!(r.body, json!({"step": "tests", "next": ""}));
    t.set_issue_checkpoint(Parameters(CheckpointParams {
        issue: "ENG-1".into(),
        clear: true,
        ..Default::default()
    }))
    .await
    .unwrap();
    assert_eq!(last(&log).method.as_str(), "DELETE");
}
