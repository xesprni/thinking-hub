use crate::{ApiError, ApiResult, AppState, config::photos};
use axum::{Json, body::Bytes, extract::State, http::StatusCode};
use image::{ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::Cursor,
};
use uuid::Uuid;

pub async fn upload(
    State(s): State<AppState>,
    bytes: Bytes,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let permit =
        s.image_slots.clone().try_acquire_owned().map_err(|_| {
            ApiError::new(StatusCode::TOO_MANY_REQUESTS, "图片正在处理，请稍后重试。")
        })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let invalid = || ApiError::bad("请选择有效的 JPG、PNG 或 WebP 图片。");
        // 先读尺寸再解码；并发许可和像素上限一起控制大图峰值内存。
        let reader = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|_| invalid())?;
        let format = reader
            .format()
            .filter(|f| matches!(f, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP))
            .ok_or_else(invalid)?;
        let (w, h) = reader.into_dimensions().map_err(|_| invalid())?;
        if u64::from(w) * u64::from(h) > photos::MAX_PIXELS || w.max(h) > photos::MAX_EDGE {
            return Err(ApiError::bad(
                "图片最多 2400 万像素，最长边不超过 8000 像素。",
            ));
        }
        let mut reader = ImageReader::with_format(Cursor::new(&bytes), format);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(photos::MAX_DECODE_BYTES);
        reader.limits(limits);
        let image = reader
            .decode()
            .map_err(|_| invalid())?
            .thumbnail(photos::OUTPUT_EDGE, photos::OUTPUT_EDGE)
            .to_rgb8();
        let name = format!("{}.jpg", Uuid::new_v4());
        let path = s.media.join(&name);
        let mut encoded = Vec::new();
        JpegEncoder::new_with_quality(&mut encoded, photos::QUALITY)
            .encode_image(&image)
            .map_err(ApiError::internal)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(ApiError::internal)?;
        if let Err(err) = std::io::Write::write_all(&mut file, &encoded) {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(ApiError::internal(err));
        }
        Ok((
            StatusCode::CREATED,
            Json(json!({ "src":format!("/media/{name}") })),
        ))
    })
    .await
    .map_err(ApiError::internal)?
}
