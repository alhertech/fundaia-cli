use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTask {
    pub id: String,
    pub name: String,
    pub command: String,
    pub schedule: String,
    pub enabled: bool,
    #[serde(default)]
    pub next_run_at: Option<String>,
    #[serde(default)]
    pub last_run: Option<TaskRun>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRun {
    pub id: String,
    pub trigger: String,
    pub status: String,
    pub started_at: String,
    #[serde(default)]
    pub duration_millis: Option<i64>,
    #[serde(default)]
    pub exit_code: Option<i64>,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TasksPage {
    #[serde(default)]
    pub tasks: Vec<ScheduledTask>,
}

#[derive(Debug, Deserialize)]
pub struct TaskPage {
    pub task: ScheduledTask,
}

#[derive(Debug, Deserialize)]
pub struct TaskRunsPage {
    #[serde(default)]
    pub runs: Vec<TaskRun>,
}

#[derive(Debug, Deserialize)]
pub struct TaskRunPage {
    pub run: TaskRun,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageCheck {
    pub outcome: String,
    pub image: String,
}

#[derive(Debug, Deserialize)]
pub struct ImageCheckPage {
    pub check: ImageCheck,
}
