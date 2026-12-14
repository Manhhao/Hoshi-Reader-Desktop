use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

const FONT_EXTENSIONS: [&str; 5] = ["ttf", "otf", "ttc", "woff", "woff2"];
const FONTS_DIR: &str = "Fonts";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontInfo {
    pub name: String,
    pub file_name: String,
}

fn fonts_dir(app: &AppHandle) -> PathBuf {
    let dir = app.path().app_data_dir().unwrap().join(FONTS_DIR);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn font_path(app: &AppHandle, file_name: &str) -> PathBuf {
    fonts_dir(app).join(file_name)
}

fn font_info(path: &Path) -> Option<FontInfo> {
    if !path.is_file() {
        return None;
    }
    let ext = path.extension()?.to_str()?.to_lowercase();
    if !FONT_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }
    Some(FontInfo {
        name: path.file_stem()?.to_str()?.to_string(),
        file_name: path.file_name()?.to_str()?.to_string(),
    })
}

#[tauri::command(async)]
pub fn list_fonts(app: AppHandle) -> Vec<FontInfo> {
    let mut fonts: Vec<FontInfo> = fs::read_dir(fonts_dir(&app))
        .into_iter()
        .flatten()
        .filter_map(|entry| font_info(&entry.ok()?.path()))
        .collect();
    fonts.sort_by(|a, b| a.name.cmp(&b.name));
    fonts
}

#[tauri::command(async)]
pub fn import_fonts(app: AppHandle, paths: Vec<String>) {
    let dir = fonts_dir(&app);
    for path in paths {
        let src = PathBuf::from(path);
        let Some(info) = font_info(&src) else {
            continue;
        };
        let destination = dir.join(info.file_name);
        if destination.exists() {
            continue;
        }
        fs::copy(&src, &destination).ok();
    }
}

#[tauri::command]
pub async fn download_stroke_order_font(app: AppHandle) -> Result<(), String> {
    let bytes = reqwest::get(
        "https://drive.google.com/uc?export=download&id=1TELymEhF0YMK0Ma-fQlpHNmZLg9Xw3zx",
    )
    .await
    .map_err(|error| error.to_string())?
    .error_for_status()
    .map_err(|error| error.to_string())?
    .bytes()
    .await
    .map_err(|error| error.to_string())?;
    fs::write(fonts_dir(&app).join("KanjiStrokeOrders_v4.005.ttf"), bytes)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn delete_font(app: AppHandle, file_name: String) {
    if file_name.contains(['/', '\\']) {
        return;
    }
    let path = font_path(&app, &file_name);
    fs::remove_file(&path).ok();
}

pub fn font_bytes(app: &AppHandle, file_name: &str) -> Option<(String, Vec<u8>)> {
    if file_name.contains(['/', '\\']) {
        return None;
    }
    let path = font_path(app, file_name);
    let mime = match path.extension()?.to_str()?.to_lowercase().as_str() {
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "ttc" => "font/collection",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => return None,
    };
    Some((mime.to_string(), fs::read(path).ok()?))
}

type Weights = std::collections::BTreeMap<u16, String>;

#[tauri::command(async)]
pub fn font_weights(app: AppHandle, name: String, file_name: String) -> Weights {
    if file_name.contains(['/', '\\']) {
        return Weights::new();
    }
    let file = (!file_name.is_empty()).then(|| font_path(&app, &file_name));
    weights(&name, file.as_deref()).unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn weights(name: &str, file: Option<&Path>) -> Option<Weights> {
    use std::ffi::{CStr, CString, c_char, c_void};
    unsafe extern "C" {
        fn hoshi_font_weights(
            name: *const c_char,
            is_file: bool,
            context: *mut c_void,
            receive: extern "C" fn(*mut c_void, u16, *const c_char),
        );
    }
    extern "C" fn receive(context: *mut c_void, weight: u16, style: *const c_char) {
        let weights = unsafe { &mut *context.cast::<Weights>() };
        weights.entry(weight).or_insert_with(|| {
            unsafe { CStr::from_ptr(style) }
                .to_string_lossy()
                .into_owned()
        });
    }
    let name = CString::new(file.and_then(Path::to_str).unwrap_or(name)).ok()?;
    let mut result = Weights::new();
    unsafe {
        hoshi_font_weights(
            name.as_ptr(),
            file.is_some(),
            (&raw mut result).cast(),
            receive,
        )
    };
    Some(result)
}

#[cfg(windows)]
fn weights(name: &str, file: Option<&Path>) -> windows::core::Result<Weights> {
    use windows::Win32::Graphics::DirectWrite::*;
    use windows::core::{BOOL, HSTRING};
    let mut result = Weights::new();
    unsafe {
        let factory: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let model = DWRITE_FONT_FAMILY_MODEL_WEIGHT_STRETCH_STYLE;
        let collection = if let Some(path) = file {
            let builder = factory.CreateFontSetBuilder()?;
            builder.AddFontFile(&HSTRING::from(path))?;
            factory.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?, model)?
        } else {
            factory.GetSystemFontCollection(false, model)?
        };
        let families = if file.is_some() {
            0..collection.GetFontFamilyCount()
        } else {
            let mut index = 0;
            let mut found = BOOL::default();
            collection.FindFamilyName(&HSTRING::from(name), &mut index, &mut found)?;
            index..index + u32::from(found.as_bool())
        };
        for index in families {
            let family = collection.GetFontFamily(index)?;
            for i in 0..family.GetFontCount() {
                let font = family.GetFont(i)?;
                let names = font.GetFaceNames()?;
                let mut style = vec![0; names.GetStringLength(0)? as usize + 1];
                names.GetString(0, &mut style)?;
                style.pop();
                result
                    .entry(font.GetWeight().0 as u16)
                    .or_insert_with(|| String::from_utf16_lossy(&style));
            }
        }
    }
    Ok(result)
}
