use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct NotesAuthor {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectNotes {
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub updated_by: Option<NotesAuthor>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NotesPage {
    pub notes: ProjectNotes,
}
