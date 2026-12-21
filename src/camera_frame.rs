//! Read only the primary VRChat Spout sender. Pixels go directly to the
//! desktop WebView, never through the engine, MCP or files on disk.
use base64::{Engine as _, engine::general_purpose::STANDARD};

#[cfg(windows)]
#[path = "camera_frame/windows.rs"]
mod native;

#[cfg(windows)]
pub fn start(
    reply: impl Fn(u64, Option<String>) + Send + 'static,
) -> Result<std::sync::mpsc::Sender<(u64, bool)>, String> {
    use std::{sync::mpsc, thread, time::Duration};
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("vrcq-camera".into())
        .spawn(move || {
            let mut source = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok((id, true)) => reply(id, native::frame(&mut source)),
                    Ok((id, false)) => {
                        source = None;
                        reply(id, None);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => source = None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(tx)
}

// Top-down 24-bit BMP, bounded to 640 pixels per side. Ignore alpha and
// avoid copying any padding or unrelated GPU memory into the WebView.
fn thumbnail(
    pixels: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
    rgba: bool,
) -> Option<String> {
    if !(1..=8192).contains(&width)
        || !(1..=8192).contains(&height)
        || pitch < width * 4
        || pixels.len() < pitch.checked_mul(height)?
    {
        return None;
    }
    let scale = width.max(height).max(640);
    let w = (width * 640 / scale).max(1);
    let h = (height * 640 / scale).max(1);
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
    let mut columns = [0; 640];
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
    Some(uri)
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
            let frame = thumbnail(&data, 1, 2, 8, rgba).unwrap();
            let bmp = STANDARD.decode(frame.split_once(',').unwrap().1).unwrap();
            assert_eq!(&bmp[54..], &expected);
            assert_eq!(i32::from_le_bytes(bmp[22..26].try_into().unwrap()), -2);
        }
        assert!(thumbnail(&data, 1, 2, 9, false).is_none());
        assert!(thumbnail(&data, 3, 1, 8, true).is_none());
    }
}
