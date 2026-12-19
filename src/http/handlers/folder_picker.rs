use laravel::prelude::*;
use serde::Serialize;

use crate::actions;

#[laravel::input]
#[validate(anyone)]
pub struct PickerForm {
    /// The folder the dialog starts at: what the reviewer already typed.
    #[validate(max_length(4096))]
    pub path: Option<String>,
}

#[derive(Serialize)]
pub struct Chosen {
    /// `None` when the reviewer closed the dialog without choosing.
    pub path: Option<String>,
}

/// Opens the system's folder dialog on the reviewer's machine and waits for the choice.
pub async fn store(Valid(form): Valid<PickerForm>) -> laravel::Result<Json<Chosen>> {
    let path = actions::folder_picker::choose(form.path.as_deref().unwrap_or_default()).await?;

    Ok(Json(Chosen { path }))
}
