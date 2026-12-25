use std::collections::BTreeMap;

use fundaia_contract::workflows::{WorkflowJobSummary, WorkflowLogLine};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Workflow {
    #[serde(rename = "repoFullName")]
    pub repo_full_name: String,
    pub branch: String,
    pub path: String,
    pub name: String,
    #[serde(default, rename = "runsOnPush")]
    pub runs_on_push: bool,
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub schedules: Vec<String>,
    #[serde(default, rename = "runsAfter")]
    pub runs_after: Vec<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct WorkflowsPage {
    pub workflows: Vec<Workflow>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkflowRun<Job = WorkflowJob> {
    pub id: String,
    pub number: u64,
    #[serde(default, rename = "repoFullName")]
    pub repo_full_name: Option<String>,
    pub branch: String,
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    #[serde(default, rename = "commitSubject")]
    pub commit_subject: Option<String>,
    #[serde(rename = "workflowPath")]
    pub workflow_path: String,
    #[serde(rename = "workflowName")]
    pub workflow_name: String,
    pub trigger: String,
    #[serde(rename = "triggeredBy")]
    pub triggered_by: String,
    #[serde(default, rename = "triggeredByName")]
    pub triggered_by_name: Option<String>,
    pub status: String,
    #[serde(default, rename = "failureMessage")]
    pub failure_message: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(default, rename = "finishedAt")]
    pub finished_at: Option<String>,
    #[serde(default = "Vec::new")]
    pub jobs: Vec<Job>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub name: String,
    pub status: String,
    #[serde(default, rename = "exitCode")]
    pub exit_code: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkflowJob {
    pub id: String,
    pub key: String,
    pub name: String,
    pub status: String,
    pub image: String,
    #[serde(default, rename = "exitCode")]
    pub exit_code: Option<i64>,
    #[serde(default, rename = "failureMessage")]
    pub failure_message: Option<String>,
    #[serde(default)]
    pub steps: Vec<WorkflowStep>,
    #[serde(default)]
    pub outputs: BTreeMap<String, String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default, rename = "artifactBytes")]
    pub artifact_bytes: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct WorkflowRunsPage {
    pub runs: Vec<WorkflowRun<WorkflowJobSummary>>,
}

#[derive(Debug, Deserialize)]
pub struct WorkflowRunPage {
    pub run: WorkflowRun,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkflowLogPage {
    pub job: WorkflowJob,
    pub lines: Vec<WorkflowLogLine>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStats {
    pub name: String,
    pub runs: u64,
    #[serde(default)]
    pub success_rate: Option<f64>,
    #[serde(default)]
    pub median_seconds: Option<f64>,
    #[serde(default)]
    pub slowest_seconds: Option<f64>,
    #[serde(default)]
    pub last_status: Option<String>,
    #[serde(default)]
    pub flaky: bool,
    #[serde(default)]
    pub failing_streak: u64,
}

#[derive(Debug, Deserialize)]
pub struct WorkflowStatsPage {
    #[serde(default)]
    pub stats: Vec<WorkflowStats>,
}
