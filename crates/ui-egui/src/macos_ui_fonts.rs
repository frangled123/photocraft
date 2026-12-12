//! Read the local macOS UI faces once. Never embed Apple fonts or change document fonts.
use std::{fs, sync::OnceLock};

use craft::ui::fonts::{FontRef, SEMIBOLD, UiFonts};
use egui::FontData;
use skrifa::{MetadataProvider, raw::FileRef, string::StringId};

fn pingfang() -> Option<Vec<u8>> {
    if let Ok(bytes) = fs::read("/System/Library/Fonts/PingFang.ttc") {
        return Some(bytes);
    }
    // Newer systems install the collection as a MobileAsset.
    for root in ["/System/Library/AssetsV2/PreinstalledAssetsV2/InstallWithOs", "/System/Library/AssetsV2"] {
        let Ok(entries) = fs::read_dir(root) else { continue };
        for folder in entries.flatten() {
            if !folder.file_name().to_string_lossy().starts_with("com_apple_MobileAsset_Font") {
                continue;
            }
            let Ok(assets) = fs::read_dir(folder.path()) else { continue };
            for asset in assets.flatten() {
                if let Ok(bytes) = fs::read(asset.path().join("AssetData/PingFang.ttc")) {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn region(language: &str) -> Option<&'static str> {
    match language {
        "zh-hans" | "en" => Some("SC"),
        "zh-hant" => Some("TC"),
        _ => None,
    }
}

fn face_index(bytes: &[u8], name: &str) -> Option<u32> {
    let FileRef::Collection(collection) = FileRef::new(bytes).ok()? else { return None };
    (0..collection.len()).find(|&i| {
        let Ok(face) = collection.get(i) else { return false };
        face.localized_strings(StringId::POSTSCRIPT_NAME).english_or_first().is_some_and(|s| s.to_string().eq_ignore_ascii_case(name))
            && face.charmap().map('文').is_some()
    })
}

static HAN: OnceLock<Option<Vec<u8>>> = OnceLock::new();

fn draws_chinese(bytes: &[u8], index: u32) -> bool {
    let Ok(face) = skrifa::FontRef::from_index(bytes, index) else { return false };
    let map = face.charmap();
    let outlines = face.outline_glyphs();
    "中文".chars().all(|c| map.map(c).and_then(|glyph| outlines.get(glyph)).is_some())
}

#[cfg(target_os = "macos")]
fn system_sans(region: &str, weight: f32) -> Option<(String, FontData)> {
    // Some macOS images expose only private PingFangUI outlines that egui cannot draw.
    // Ask Core Text for the public regional faces, keeping their actual TTC indices.
    type Faces = Vec<(String, f32, FontData)>;
    static SC: OnceLock<Faces> = OnceLock::new();
    static TC: OnceLock<Faces> = OnceLock::new();
    let cache = if region == "TC" { &TC } else { &SC };
    let faces = cache.get_or_init(|| {
        let mut collection = fontique::Collection::default();
        for family in [format!("PingFang {region}"), format!("Heiti {region}")] {
            let Some(info) = collection.family_by_name(&family) else { continue };
            let mut faces = Vec::new();
            for face in info.fonts() {
                let Some(blob) = face.load(None) else { continue };
                if draws_chinese(blob.as_ref(), face.index()) {
                    let data = FontData::from_blob(std::sync::Arc::new(blob), face.index());
                    faces.push((family.clone(), face.weight().value(), data));
                }
            }
            if !faces.is_empty() {
                return faces;
            }
        }
        Vec::new()
    });
    let (family, actual, data) = faces.iter().min_by(|a, b| (a.1 - weight).abs().total_cmp(&(b.1 - weight).abs()))?;
    Some((format!("{family} {actual}"), data.clone()))
}

fn chinese(region: &str, style: &str, weight: f32) -> Option<(String, FontData)> {
    let name = format!("PingFang{region}-{style}");
    if let Some(bytes) = HAN.get_or_init(pingfang).as_deref()
        && let Some(index) = face_index(bytes, &name)
        && draws_chinese(bytes, index)
    {
        let mut data = FontData::from_static(bytes);
        data.index = index;
        return Some((name, data));
    }
    #[cfg(target_os = "macos")]
    if let Some(face) = system_sans(region, weight) {
        return Some(face);
    }
    let _ = weight;
    #[cfg(fork_ui_sans)]
    {
        let bytes = include_bytes!(env!("FORK_UI_SANS"));
        return Some(("UI Noto Sans CJK SC".into(), FontData::from_static(bytes)));
    }
    #[cfg(not(fork_ui_sans))]
    None
}

pub(crate) fn prefer(mut fonts: UiFonts<'static>, language: &str) -> UiFonts<'static> {
    let Some(region) = region(language) else { return fonts };
    static SF: OnceLock<Option<Vec<u8>>> = OnceLock::new();

    let sf = SF.get_or_init(|| fs::read("/System/Library/Fonts/SFNS.ttf").ok()).as_deref();
    let Some(sf) = sf.filter(|b| skrifa::FontRef::new(b).is_ok_and(|f| f.charmap().map('A').is_some())) else { return fonts };

    for (family, style, weight) in
        [(FontRef::proportional(), "Regular", 400.0), (FontRef::named("medium"), "Medium", 500.0), (FontRef::named(SEMIBOLD), "Semibold", 600.0)]
    {
        let mut latin = FontData::from_static(sf);
        latin.tweak.coords.push(*b"wght", weight);
        latin.tweak.coords.push(*b"opsz", 13.0);
        fonts = fonts.app_face(&format!("SFNS-{style}"), latin, std::slice::from_ref(&family));
        if let Some((name, data)) = chinese(region, style, weight) {
            fonts = fonts.app_face(&name, data, &[family]);
        }
    }
    fonts
}

#[test]
fn macos_interface_fonts() {
    assert_eq!(region("ja"), None);
    assert_eq!(face_index(b"invalid", "PingFangSC-Regular"), None);
    for (language, expected) in [("zh-hans", "SC"), ("zh-hant", "TC"), ("en", "SC")] {
        assert_eq!(region(language), Some(expected));
        #[cfg(not(target_os = "macos"))]
        let fonts = prefer(UiFonts::new(&craft::ui::fonts::I18nScripts), language).ui_language(language);
        #[cfg(target_os = "macos")]
        let fonts = crate::theme::ui_fonts(&egui::Context::default(), language);
        let stack = fonts.stack();
        for (family, style) in [(FontRef::proportional(), "Regular"), (FontRef::named(SEMIBOLD), "Semibold")] {
            let chain = stack.chain(&family);
            eprintln!("{language} {style} {:?}", chain.iter().take(3).collect::<Vec<_>>());
            if cfg!(target_os = "macos") {
                assert!(chain[0].starts_with(&format!("SFNS-{style}")));
                let (name, data) = chinese(expected, style, if style == "Regular" { 400.0 } else { 600.0 }).expect("Chinese sans face");
                assert!(chain[1].starts_with(&name));
                assert!(draws_chinese(data.font.as_ref().as_ref(), data.index));
                if let Some(bytes) = HAN.get_or_init(pingfang).as_deref()
                    && let Some(index) = face_index(bytes, &format!("PingFang{expected}-{style}"))
                    && draws_chinese(bytes, index)
                {
                    assert_eq!(name, format!("PingFang{expected}-{style}"));
                }
            } else {
                assert!(!chain.iter().any(|s| s.starts_with("SFNS-")));
            }
        }
    }
}
