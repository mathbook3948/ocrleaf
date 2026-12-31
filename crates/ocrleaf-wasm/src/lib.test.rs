use super::*;

#[test]
fn reads_a_blank_page_into_empty_json() {
    let (width, height) = (64, 48);
    let pixels = vec![255u8; width * height];
    let raw = read_page_json(width, height, Some(300), &pixels, true, 0.2).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();

    assert_eq!(parsed["lines"], serde_json::json!([]));
    assert_eq!(parsed["rules"], serde_json::json!([]));
    assert_eq!(parsed["tables"], serde_json::json!([]));
    assert_eq!(parsed["rotation"], 0);
    assert_eq!(parsed["plain_text"], "");
    assert_eq!(parsed["markdown"], "");
}

#[test]
fn rejects_mismatched_pixel_length() {
    let error = read_page_json(16, 16, Some(300), &[255u8; 10], true, 0.2).unwrap_err();

    assert!(!error.is_empty());
}
