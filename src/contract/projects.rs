use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct FavoritePage {
    pub favorite: bool,
}
