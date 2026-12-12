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
    // Ask Core Text via the same font index as the framework if Apple relocates the asset.
    #[cfg(target_os = "macos")]
    {
        let family = fontique::Collection::default().family_by_name("PingFang SC")?;
        let blob = family.fonts().iter().find_map(|face| face.load(None))?;
        return Some(blob.as_ref().to_vec());
    }
    #[cfg(not(target_os = "macos"))]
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

pub(crate) fn prefer(mut fonts: UiFonts<'static>, language: &str) -> UiFonts<'static> {
    let Some(region) = region(language) else { return fonts };
    static SF: OnceLock<Option<Vec<u8>>> = OnceLock::new();

    let sf = SF.get_or_init(|| fs::read("/System/Library/Fonts/SFNS.ttf").ok()).as_deref();
    let Some(sf) = sf.filter(|b| skrifa::FontRef::new(b).is_ok_and(|f| f.charmap().map('A').is_some())) else { return fonts };
    let han = HAN.get_or_init(pingfang).as_deref();
    for (family, style, weight) in
        [(FontRef::proportional(), "Regular", 400.0), (FontRef::named("medium"), "Medium", 500.0), (FontRef::named(SEMIBOLD), "Semibold", 600.0)]
    {
        let mut latin = FontData::from_static(sf);
        latin.tweak.coords.push(*b"wght", weight);
        latin.tweak.coords.push(*b"opsz", 13.0);
        fonts = fonts.app_face(&format!("SFNS-{style}"), latin, std::slice::from_ref(&family));
        if let Some(bytes) = han {
            let name = format!("PingFang{region}-{style}");
            if let Some(index) = face_index(bytes, &name) {
                let mut data = FontData::from_static(bytes);
                data.index = index;
                fonts = fonts.app_face(&name, data, &[family]);
            }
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
                assert!(HAN.get_or_init(pingfang).is_some(), "macOS PingFang collection unavailable");
                assert!(chain[1].starts_with(&format!("PingFang{expected}-{style}")));
            } else {
                assert!(!chain.iter().any(|s| s.starts_with("SFNS-")));
            }
        }
    }
}
