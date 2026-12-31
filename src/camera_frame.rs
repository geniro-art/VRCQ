//! Read only the primary VRChat Spout sender. Pixels go directly to the
//! desktop WebView, never through the engine, MCP or files on disk.
use base64::{Engine as _, engine::general_purpose::STANDARD};

#[cfg(windows)]
#[path = "camera_frame/windows.rs"]
mod native;

pub struct Frame {
    pub image: String,
    pub width: usize,
    pub height: usize,
    pub preview_width: usize,
    pub preview_height: usize,
}

#[cfg(windows)]
pub fn start<T: Send + 'static>(
    reply: impl Fn(T, Option<Frame>) + Send + 'static,
) -> Result<std::sync::mpsc::Sender<(T, Option<usize>)>, String> {
    use std::{sync::mpsc, thread, time::Duration};
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("vrcq-camera".into())
        .spawn(move || {
            let mut source = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok((to, Some(edge))) => reply(to, native::frame(&mut source, edge)),
                    Ok((to, None)) => {
                        source = None;
                        reply(to, None);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => source = None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(tx)
}

// Top-down 24-bit BMP. Scale the long edge down only. Ignore alpha and
// avoid copying any padding or unrelated GPU memory into the WebView.
fn thumbnail(
    pixels: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
    rgba: bool,
    edge: usize,
) -> Option<Frame> {
    if !(1..=1920).contains(&edge)
        || !(1..=8192).contains(&width)
        || !(1..=8192).contains(&height)
        || pitch < width * 4
        || pixels.len() < pitch.checked_mul(height)?
    {
        return None;
    }
    let scale = width.max(height).max(edge);
    let w = (width * edge / scale).max(1);
    let h = (height * edge / scale).max(1);
    let stride = (w * 3 + 3) & !3;
    let size = 54 + stride * h;
    let mut bmp = vec![0u8; size];
    bmp[0..2].copy_from_slice(b"BM");
    for (offset, word) in [
        (2, size as i32),
        (10, 54),
        (14, 40),
        (18, w as i32),
        (22, -(h as i32)),
    ] {
        bmp[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    bmp[26] = 1;
    bmp[28] = 24;
    let mut columns = [0; 1920];
    for (x, column) in columns[..w].iter_mut().enumerate() {
        *column = x * width / w * 4;
    }
    for (y, row) in bmp[54..].chunks_exact_mut(stride).enumerate() {
        let start = y * height / h * pitch;
        let src = &pixels[start..start + width * 4];
        for (&i, out) in columns.iter().zip(row[..3 * w].chunks_exact_mut(3)) {
            out.copy_from_slice(&src[i..i + 3]);
            if rgba {
                out.swap(0, 2)
            }
        }
    }
    const PREFIX: &str = "data:image/bmp;base64,";
    let mut uri = String::with_capacity(PREFIX.len() + 4 * size.div_ceil(3));
    uri.push_str(PREFIX);
    STANDARD.encode_string(bmp, &mut uri);
    Some(Frame {
        image: uri,
        width,
        height,
        preview_width: w,
        preview_height: h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_preserves_rows_and_drops_padding() {
        let data = [1, 2, 3, 40, 50, 60, 70, 80, 4, 5, 6, 90, 91, 92, 93, 94];
        for (rgba, expected) in [
            (true, [3, 2, 1, 0, 6, 5, 4, 0]),
            (false, [1, 2, 3, 0, 4, 5, 6, 0]),
        ] {
            let frame = thumbnail(&data, 1, 2, 8, rgba, 640).unwrap();
            let bmp = STANDARD
                .decode(frame.image.split_once(',').unwrap().1)
                .unwrap();
            assert_eq!(&bmp[54..], &expected);
            assert_eq!(i32::from_le_bytes(bmp[22..26].try_into().unwrap()), -2);
        }
        assert!(thumbnail(&data, 1, 2, 9, false, 640).is_none());
        assert!(thumbnail(&data, 3, 1, 8, true, 640).is_none());
    }

    #[test]
    fn resolution_preserves_aspect_and_never_upscales() {
        let pixels = vec![0; 1280 * 720 * 4];
        for (w, h, edge, expected) in [
            (1280, 720, 640, (640, 360)),
            (720, 1280, 960, (540, 960)),
            (1280, 720, 1920, (1280, 720)),
            (800, 600, 640, (640, 480)),
        ] {
            let f = thumbnail(&pixels, w, h, w * 4, true, edge).unwrap();
            assert_eq!((f.width, f.height), (w, h));
            assert_eq!((f.preview_width, f.preview_height), expected);
        }
        for invalid in [0, 1921, usize::MAX] {
            assert!(thumbnail(&pixels, 1, 1, 4, true, invalid).is_none());
        }
    }
}
