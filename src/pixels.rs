//! Explicit Windows-only image operations. Decode the checked byte snapshot.
use crate::{
    FILE_LIMIT, Report,
    clean::{self, CopyReport},
    inspect, read_source,
};
use flate2::{Compression, write::ZlibEncoder};
use std::{fs::OpenOptions, io::Write, path::Path};
use windows::{
    Graphics::Imaging::*, Media::Ocr::OcrEngine, Storage::Streams::*, Win32::System::WinRT::*,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: constructed only after a successful RoInitialize on this thread.
        unsafe { RoUninitialize() }
    }
}
fn init() -> Result<Apartment> {
    // SAFETY: called on the CLI thread or a fresh worker, paired by Drop.
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    Ok(Apartment)
}
fn decode(data: &[u8]) -> Result<(BitmapDecoder, u32, u32)> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(data)?;
    if writer.StoreAsync()?.join()? as usize != data.len() {
        return Err("Incomplete image stream".into());
    }
    writer.DetachStream()?;
    stream.Seek(0)?;
    let d = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
    if w == 0 || h == 0 || w > 8192 || h > 8192 || w * h > 8_000_000 || d.FrameCount()? != 1 {
        return Err("Requires one frame, up to 8 MP and 8192 per side".into());
    }
    Ok((d, w, h))
}
fn checked(data: &[u8], r: &Report) -> Result<Vec<u8>> {
    if data.len() > FILE_LIMIT
        || !matches!(
            (r.format, crate::ext(&r.file).as_str()),
            ("PNG", "png") | ("JPEG", "jpg" | "jpeg")
        )
    {
        return Err("Requires a supported JPEG or PNG with matching extension".into());
    }
    Ok(clean::image_payload(data)?.0)
}
fn recognize(bytes: &[u8], r: &Report) -> Result<String> {
    let _apt = init()?;
    let (decoder, w, h) = decode(&checked(bytes, r)?)?;
    if w.max(h) > OcrEngine::MaxImageDimension()? {
        return Err("OCR dimension limit".into());
    }
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let bitmap = decoder
        .GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?
        .join()?;
    let text = engine.RecognizeAsync(&bitmap)?.join()?.Text()?;
    if text.len() > 262144 {
        return Err("OCR text limit".into());
    }
    Ok(text.to_string_lossy())
}
pub fn ocr(path: &Path) -> Report {
    let Ok(bytes) = read_source(path) else {
        return crate::inspect_file(path);
    };
    let mut r = inspect(
        &path.file_name().unwrap_or_default().to_string_lossy(),
        &bytes,
    );
    match recognize(&bytes, &r) {
        Ok(s) => {
            crate::privacy_hints(&mut r, &s, "Windows OCR");
            r.limit(if s.trim().is_empty(){"Windows OCR returned no text. Check pixels manually."}else{"Windows OCR inspected recognized text only. Language, layout and recognition errors can hide content."});
        }
        Err(_) => {
            r.limit("Windows OCR unavailable, image unsupported or limit reached. No OCR coverage.")
        }
    }
    r
}
struct Image {
    w: u32,
    h: u32,
    rgb: Vec<u8>,
}
fn flatten(data: &[u8]) -> Result<Image> {
    let (d, w, h) = decode(data)?;
    let rgba = d
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Straight,
            &BitmapTransform::new()?,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?
        .DetachPixelData()?;
    if rgba.len() != w as usize * h as usize * 4 {
        return Err("Unexpected pixel buffer".into());
    }
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in rgba.as_chunks::<4>().0 {
        for &c in &p[..3] {
            rgb.push((255 - ((255 - c as u32) * p[3] as u32 + 127) / 255) as u8)
        }
    }
    Ok(Image { w, h, rgb })
}
fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend((payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(tag);
    out.extend(payload);
    out.extend(crc32fast::hash(&out[start..]).to_be_bytes());
}
fn encode(img: &Image) -> Result<Vec<u8>> {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = img.w.to_be_bytes().to_vec();
    header.extend(img.h.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(&mut data, b"IHDR", &header);
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    for line in img.rgb.chunks_exact((img.w * 3) as usize) {
        z.write_all(&[0])?;
        z.write_all(line)?;
    }
    chunk(&mut data, b"IDAT", &z.finish()?);
    chunk(&mut data, b"IEND", &[]);
    Ok(data)
}
pub const MASK_SCOPE: &str = "Flat RGB PNG. Selected rectangles decoded and checked black. Outside selected regions is not certified.";
pub fn mask(
    path: &Path,
    dest: &Path,
    expected: Option<&str>,
    rects: &[[u32; 4]],
) -> Result<CopyReport> {
    if !(1..=32).contains(&rects.len()) || crate::ext(&dest.to_string_lossy()) != "png" {
        return Err("Choose 1–32 rectangles and a new PNG filename".into());
    }
    let _apt = init()?;
    let data = read_source(path)?;
    let source = inspect(
        &path.file_name().unwrap_or_default().to_string_lossy(),
        &data,
    );
    if expected.is_some_and(|s| s != source.sha256) {
        return Err("Source changed. Rescan first".into());
    }
    let mut img = flatten(&checked(&data, &source)?)?;
    for &[x, y, w, h] in rects {
        if w == 0 || h == 0 || x >= img.w || y >= img.h || w > img.w - x || h > img.h - y {
            return Err("Invalid rectangle".into());
        }
        for j in y..y + h {
            let start = ((j * img.w + x) * 3) as usize;
            img.rgb[start..start + (w * 3) as usize].fill(0);
        }
    }
    let bytes = encode(&img)?;
    let output_path = clean::output_path(dest)?;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output_path)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    drop(f);
    let read = read_source(&output_path)?;
    if read != bytes || read_source(path)? != data {
        return Err("Read-back or source mismatch".into());
    }
    let decoded = flatten(&read)?;
    if decoded.w != img.w || decoded.h != img.h || decoded.rgb != img.rgb {
        return Err("Pixel read-back mismatch".into());
    }
    for &[x, y, w, h] in rects {
        for j in y..y + h {
            for i in x..x + w {
                let start = ((j * decoded.w + i) * 3) as usize;
                if decoded.rgb[start..start + 3] != [0, 0, 0] {
                    return Err("Mask pixel validation failed".into());
                }
            }
        }
    }
    let mut output = inspect(&dest.file_name().unwrap().to_string_lossy(), &read);
    output.limit("Mask pixels checked. Outside selected regions is not certified.");
    Ok(CopyReport {
        source,
        output,
        removed: vec!["Metadata and alpha".into()],
        scope: MASK_SCOPE,
    })
}

/// Return only a bounded flattened preview to the embedded view.
pub fn preview(path: &Path, expected: &str) -> Result<(u32, u32, u32, u32, String)> {
    use std::fmt::Write;
    let _apt = init()?;
    let data = read_source(path)?;
    let report = inspect(
        &path.file_name().unwrap_or_default().to_string_lossy(),
        &data,
    );
    if report.sha256 != expected {
        return Err("Source changed. Rescan.".into());
    }
    let img = flatten(&checked(&data, &report)?)?;
    let stride = img.w.max(img.h).div_ceil(900);
    let (pw, ph) = (img.w.div_ceil(stride), img.h.div_ceil(stride));
    let mut hex = String::with_capacity((pw * ph * 6) as usize);
    for y in 0..ph {
        for x in 0..pw {
            let offset = ((y * img.h / ph * img.w + x * img.w / pw) * 3) as usize;
            for b in &img.rgb[offset..offset + 3] {
                write!(hex, "{b:02x}")?;
            }
        }
    }
    Ok((img.w, img.h, pw, ph, hex))
}
