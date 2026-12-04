//! The offer of Object Selection's model, from the tool's gear menu: the download has a size and
//! terms a person agrees to, so it is asked for, never started by a selection. Download is not the
//! default button, so Enter never agrees to terms.

use craft::ui::dialog::{PromptAnswer, PromptChoice, StandardPrompt};
use photocraft_engine::smartselect_cmds::OBJECT_MODEL_INSTALL_CMD;
use photocraft_engine::subject_model::ModelOffer;
use serde_json::json;

use super::alerts;
use crate::PhotocraftApp;

/// The tag of the offer's prompt.
pub(crate) struct ObjectModelAsk;

/// What the download would fetch, while the model needs one to run.
pub fn offer(app: &PhotocraftApp) -> Option<ModelOffer> {
    app.session.object_model.as_ref()?.offer()
}

/// Opens the offer: the model, its size, its folder and its terms.
pub fn open(app: &mut PhotocraftApp) {
    let Some(offer) = offer(app) else { return };
    let size = (offer.download_bytes / 1_000_000).to_string();
    let message = crate::i18n::fmt(
        tl!(
            "{model} finds the object in a rectangle you drag much better than the built-in method. It runs on this computer, so your pictures stay there. It needs a one-time download of {size} MB."
        ),
        &[("model", &offer.model), ("size", &size)],
    );
    let mut prompt = StandardPrompt::custom(message).title(tl!("Object Selection Model").to_owned());
    if !offer.folder.is_empty() {
        prompt = prompt.paragraph(crate::i18n::fmt(tl!("It will be saved in {folder}."), &[("folder", &offer.folder)]));
    }
    let prompt = prompt
        .details(tl!("Terms").to_owned(), offer.terms)
        .button(PromptChoice::Alternate, tl!("Download").to_owned())
        .button(PromptChoice::Cancel, tl!("Cancel").to_owned())
        .tag(ObjectModelAsk);
    // An `Err` is a question already open: this one waits for it.
    let _ = alerts::open_prompt(app, prompt);
}

/// The `PROMPTS` entry: Download starts the download, anything else nothing. `false` for another
/// family's answer.
pub(crate) fn answer(app: &mut PhotocraftApp, _ctx: &egui::Context, answer: &mut PromptAnswer) -> bool {
    if answer.take_tag::<ObjectModelAsk>().is_none() {
        return false;
    }
    if answer.choice == PromptChoice::Alternate
        && let Err(error) = app.run_command(OBJECT_MODEL_INSTALL_CMD, json!({"acceptTerms": true}))
    {
        alerts::report_error(app, error);
    }
    true
}
