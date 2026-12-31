//! Apple Vision OCR via objc2 raw class lookup (no objc2-vision crate).
//! macOS only; other platforms return an honest error.

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::msg_send;
    use objc2_foundation::{NSArray, NSData, NSString};
    use std::ffi::CStr;

    #[link(name = "Vision", kind = "framework")]
    extern "C" {}

    fn class(name: &CStr) -> Result<&'static AnyClass, String> {
        AnyClass::get(name)
            .ok_or_else(|| format!("Vision class {name:?} not found"))
    }

    pub fn recognise(png_path: &str) -> Result<String, String> {
        let data = std::fs::read(png_path).map_err(|e| e.to_string())?;
        autoreleasepool(|_| unsafe {
            let req_cls = class(c"VNRecognizeTextRequest")?;
            let req: Retained<AnyObject> = msg_send![req_cls, new];
            let lang = NSString::from_str("ja-JP");
            let langs = NSArray::from_slice(&[&*lang]);
            let _: () = msg_send![&*req, setRecognitionLanguages: &*langs];
            // VNRequestTextRecognitionLevelAccurate = 0
            let _: () = msg_send![&*req, setRecognitionLevel: 0isize];
            let _: () = msg_send![&*req, setUsesLanguageCorrection: true];

            let ns_data = NSData::with_bytes(&data);
            let handler_cls = class(c"VNImageRequestHandler")?;
            let empty: Retained<AnyObject> =
                msg_send![class(c"NSDictionary")?, new];
            let handler: Retained<AnyObject> = msg_send![
                msg_send![handler_cls, alloc],
                initWithData: &*ns_data,
                options: &*empty
            ];
            let requests = NSArray::from_slice(&[&*req]);
            let mut err: *mut AnyObject = std::ptr::null_mut();
            let ok: bool = msg_send![&*handler, performRequests: &*requests, error: &mut err];
            if !ok {
                return Err("Vision performRequests failed".into());
            }
            let results: *mut NSArray<AnyObject> = msg_send![&*req, results];
            if results.is_null() {
                return Ok(String::new());
            }
            let mut lines: Vec<(f64, String)> = Vec::new();
            for obs in (*results).iter() {
                let candidates: *mut NSArray<AnyObject> =
                    msg_send![&*obs, topCandidates: 1usize];
                if candidates.is_null() {
                    continue;
                }
                if let Some(top) = (*candidates).firstObject() {
                    let s: *mut NSString = msg_send![&*top, string];
                    if !s.is_null() {
                        // boundingBox origin y (bottom-left): sort descending
                        let bbox: [f64; 4] = msg_send![&*obs, boundingBox];
                        lines.push((bbox[1], (*s).to_string()));
                    }
                }
            }
            lines.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            Ok(lines.into_iter().map(|(_, t)| t).collect::<Vec<_>>().join("\n"))
        })
    }
}

#[cfg(target_os = "macos")]
pub fn recognise(png_path: &str) -> Result<String, String> {
    mac::recognise(png_path)
}

#[cfg(not(target_os = "macos"))]
pub fn recognise(_png_path: &str) -> Result<String, String> {
    Err("OCR needs macOS Vision".into())
}

/// Clipboard image via NSPasteboard: (change_count, png_bytes if image present).
/// No Screen Recording permission needed, unlike screencapture.
#[cfg(target_os = "macos")]
pub fn clipboard_image() -> (i64, Option<Vec<u8>>) {
    use objc2::rc::autoreleasepool;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::msg_send;
    use objc2_foundation::NSString;
    autoreleasepool(|_| unsafe {
        let Some(cls) = AnyClass::get(c"NSPasteboard") else {
            return (0, None);
        };
        let pb: *mut AnyObject = msg_send![cls, generalPasteboard];
        if pb.is_null() {
            return (0, None);
        }
        let count: i64 = msg_send![pb, changeCount];
        let ty = NSString::from_str("public.png");
        let data: *mut AnyObject = msg_send![pb, dataForType: &*ty];
        if data.is_null() {
            return (count, None);
        }
        let len: usize = msg_send![data, length];
        let bytes: *const u8 = msg_send![data, bytes];
        if bytes.is_null() || len == 0 {
            return (count, None);
        }
        (count, Some(std::slice::from_raw_parts(bytes, len).to_vec()))
    })
}

#[cfg(not(target_os = "macos"))]
pub fn clipboard_image() -> (i64, Option<Vec<u8>>) {
    (0, None)
}
