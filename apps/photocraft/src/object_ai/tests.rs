use craft_ai_core::{CapabilityId, Request};

use super::*;

fn seg(area: Option<[f32; 4]>, clicks: Vec<(f32, f32, bool)>) -> SegmentRequest {
    SegmentRequest { rgb: vec![0; 2 * 2 * 3], width: 2, height: 2, area, clicks }
}

/// The box and the clicks reach the tool as the shared layer reads them back.
#[test]
fn the_box_and_the_clicks_reach_the_request() {
    let base = || Request::new(CapabilityId::parse("image.segment").unwrap());
    let request = with_prompts(base(), &seg(Some([0.1, 0.2, 0.8, 0.9]), vec![(0.5, 0.5, true), (0.25, 0.75, false)]));
    assert_eq!(segment::area(&request).unwrap(), Some(Area { x0: 0.1, y0: 0.2, x1: 0.8, y1: 0.9 }));
    assert_eq!(segment::clicks(&request).unwrap(), vec![Click { x: 0.5, y: 0.5, positive: true }, Click { x: 0.25, y: 0.75, positive: false }]);
    let bare = with_prompts(base(), &seg(None, Vec::new()));
    assert_eq!(segment::area(&bare).unwrap(), None);
}

/// A real selection on the model set up on this computer: `CRAFT_TEST_PICTURE` names a picture,
/// and the box is its middle. Run with `--ignored` after the model is downloaded.
#[test]
#[ignore = "needs the downloaded model and CRAFT_TEST_PICTURE"]
fn live_box_selection_on_the_downloaded_model() {
    let path = std::env::var("CRAFT_TEST_PICTURE").expect("CRAFT_TEST_PICTURE names a picture");
    let picture = photocraft_codecs::decode(&std::fs::read(path).unwrap()).unwrap();
    let channels = picture.layout().channels();
    let rgb: Vec<u8> = picture.data().chunks_exact(channels).flat_map(|px| if channels >= 3 { [px[0], px[1], px[2]] } else { [px[0]; 3] }).collect();
    let model = SharedObjectModel::over(CraftSubject::standard(TOOL, ENGINE).unwrap());
    assert_eq!(model.unavailable(), None);
    let req = SegmentRequest { rgb, width: picture.width(), height: picture.height(), area: Some([0.2, 0.1, 0.8, 0.95]), clicks: Vec::new() };
    let started = std::time::Instant::now();
    let answer = model.segment(&req, &|| false).unwrap();
    let covered = answer.mask.iter().filter(|v| **v >= 128).count();
    println!("matched {} covered {} of {} in {:?}", answer.matched, covered, answer.mask.len(), started.elapsed());
    assert!(answer.matched && covered > 0 && covered < answer.mask.len());
}
