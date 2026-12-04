//! Object Selection's model: the shared Craft AI layer's `select-subject` tool (SAM 2.1 on the
//! built-in rten engine, which runs on the processor), seen by the engine as a
//! [`photocraft_engine::object_model::ObjectModel`]. The shared-layer client is the one Select
//! Subject and Remove Background use ([`CraftSubject`]), on another tool.
//!
//! Only a model on this computer is used: the picture is never sent elsewhere, and a model that
//! would is reported as unavailable, so Object Selection keeps its classical method.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use craft_ai_core::Payload;
use craft_ai_core::segment::{self, Area, Click};
use photocraft_engine::object_model::{ObjectModel, SegmentAnswer, SegmentRequest};
use photocraft_engine::subject_model::{ModelError, ModelOffer, ModelStatus, SubjectImage};

use crate::subject_ai::{CraftSubject, decode_mask, fit_mask};

/// The catalogue id of the tool.
const TOOL: &str = "select-subject";
/// The built-in engine PhotoCraft runs it on.
const ENGINE: &str = "rten";
/// How long a status answer is reused: the shared settings are read on every status call, and
/// Object Selection asks on each drag.
const STATUS_TTL: Duration = Duration::from_secs(2);

/// The model Object Selection runs on, or `None` when the shared layer can't be reached, in which
/// case Object Selection uses its classical method.
pub fn model() -> Option<Arc<dyn ObjectModel>> {
    match CraftSubject::standard(TOOL, ENGINE) {
        Ok(craft) => Some(Arc::new(SharedObjectModel::over(craft))),
        Err(e) => {
            eprintln!("object selection model unavailable: {}", e.message);
            None
        }
    }
}

/// [`ObjectModel`] over the shared `select-subject` tool.
pub struct SharedObjectModel {
    craft: CraftSubject,
    status: Mutex<Option<(Instant, ModelStatus)>>,
}

impl SharedObjectModel {
    fn over(craft: CraftSubject) -> Self {
        Self { craft, status: Mutex::new(None) }
    }

    /// The tool's status, at most [`STATUS_TTL`] old.
    fn status(&self) -> ModelStatus {
        let mut cached = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, status)) = cached.as_ref()
            && at.elapsed() < STATUS_TTL
        {
            return status.clone();
        }
        let status = self.craft.tool_status();
        *cached = Some((Instant::now(), status.clone()));
        status
    }

    fn forget_status(&self) {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// `request` with the box and the clicks of `req` as its parameters.
fn with_prompts(mut request: craft_ai_core::Request, req: &SegmentRequest) -> craft_ai_core::Request {
    if let Some([x0, y0, x1, y1]) = req.area {
        request = segment::with_area(request, Area { x0, y0, x1, y1 });
    }
    if !req.clicks.is_empty() {
        let clicks: Vec<Click> = req.clicks.iter().map(|&(x, y, positive)| Click { x, y, positive }).collect();
        request = segment::with_clicks(request, &clicks);
    }
    request
}

/// The words of a failure; a cancel says so.
fn words(e: ModelError) -> String {
    match e {
        ModelError::Cancelled => "Cancelled.".to_owned(),
        ModelError::Failed(message) => message,
    }
}

impl ObjectModel for SharedObjectModel {
    fn unavailable(&self) -> Option<String> {
        match self.status() {
            ModelStatus::Ready { .. } => None,
            ModelStatus::Offer(offer) => Some(format!("{} is not downloaded yet.", offer.model)),
            ModelStatus::Unavailable { reason } => Some(reason),
        }
    }

    fn segment(&self, req: &SegmentRequest, cancelled: &(dyn Fn() -> bool + Sync)) -> Result<SegmentAnswer, String> {
        let image = SubjectImage { width: req.width, height: req.height, rgb: req.rgb.clone() };
        // The box and the clicks are fractions of the picture, so they hold for a picture sent smaller.
        let (request, sent_width, sent_height) = self.craft.request(&image).map_err(words)?;
        let outputs = self.craft.run(with_prompts(request, req), &|| cancelled()).map_err(words)?;
        let Some(Payload::Inline { data, .. }) = segment::mask(&outputs) else {
            return Err("The model gave no mask.".to_owned());
        };
        let mask = decode_mask(data, sent_width, sent_height).map_err(words)?;
        let mask = fit_mask(mask, (sent_width, sent_height), (req.width, req.height));
        let matched = segment::read_found(&outputs).map_or_else(|| mask.iter().any(|v| *v >= 128), |found| found.matched);
        Ok(SegmentAnswer { mask, matched })
    }

    fn offer(&self) -> Option<ModelOffer> {
        match self.status() {
            ModelStatus::Offer(offer) => Some(offer),
            _ => None,
        }
    }

    fn install(&self, progress: &dyn Fn(f32, &str), cancelled: &dyn Fn() -> bool) -> Result<(), Option<String>> {
        let done = self.craft.install_files(progress, cancelled, "Downloading object selection model", "Checking object selection model");
        self.forget_status();
        done.map_err(|e| match e {
            ModelError::Cancelled => None,
            ModelError::Failed(message) => Some(message),
        })
    }
}

#[cfg(test)]
mod tests;
