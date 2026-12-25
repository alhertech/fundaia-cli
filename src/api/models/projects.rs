use serde::{Deserialize, Serialize};

use super::Service;

#[derive(Debug, Deserialize)]
pub struct ProjectsPage {
    pub projects: Vec<Project>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub environment_name: String,
    #[serde(default)]
    pub service_count: u32,
    #[serde(default)]
    pub online_count: u32,
    #[serde(default)]
    pub services: Vec<Service>,
}

#[derive(Debug, Deserialize)]
pub struct ProjectCreated {
    pub project: Project,
}

#[derive(Debug, Deserialize)]
pub struct ProjectPicture {
    pub source: String,
    #[serde(default)]
    pub origin: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PicturePage {
    #[serde(default)]
    pub image: Option<ProjectPicture>,
}

#[derive(Debug, Deserialize)]
pub struct ProjectPicturePage {
    pub project: PicturePage,
}

#[derive(Debug, Deserialize)]
pub struct PictureSearch {
    pub outcome: String,
    #[serde(default)]
    pub image: Option<ProjectPicture>,
    #[serde(default)]
    pub searched: Vec<String>,
}
