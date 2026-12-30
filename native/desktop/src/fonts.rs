//! Use installed fonts for both native text layout and embedded SVG labels.
//! Font collections (TTC) need the selected face index as well as the bytes.
use eframe::egui::{self, FontFamily};
use resvg::usvg::fontdb::{Database, Family, Query, Weight, ID};
use std::sync::{Arc, OnceLock};

const KOREAN: &[&str] = &[
    "Malgun Gothic",
    "Apple SD Gothic Neo",
    "Noto Sans CJK KR",
    "Noto Sans KR",
    "NanumGothic",
    "UnDotum",
];
const JAPANESE: &[&str] = &[
    "Hiragino Sans",
    "Hiragino Kaku Gothic ProN",
    "Noto Sans CJK JP",
    "Noto Sans JP",
    "Meiryo",
    "IPAexGothic",
    "IPAGothic",
];
const LATIN: &[&str] = &[
    "Helvetica Neue",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
];

fn find(db: &Database, families: &[&str], weight: Weight) -> Option<ID> {
    families.iter().find_map(|name| {
        db.query(&Query {
            families: &[Family::Name(name)],
            weight,
            ..Default::default()
        })
    })
}

pub fn database() -> Arc<Database> {
    static DB: OnceLock<Arc<Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = Database::new();
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("SystemRoot") {
            let fonts = std::path::PathBuf::from(root).join("Fonts");
            for name in ["malgun.ttf", "malgunbd.ttf", "meiryo.ttc", "segoeui.ttf"] {
                if let Ok(font) = std::fs::read(fonts.join(name)) {
                    db.load_font_data(font)
                }
            }
        }
        #[cfg(unix)]
        db.load_system_fonts();
        if let Some(face) = [KOREAN, JAPANESE, LATIN, &["Segoe UI"]]
            .iter()
            .find_map(|names| find(&db, names, Weight::NORMAL))
            .and_then(|id| db.face(id))
        {
            db.set_sans_serif_family(face.families[0].0.clone());
        }
        Arc::new(db)
    })
    .clone()
}

#[cfg(test)]
pub fn has_korean() -> bool {
    find(&database(), KOREAN, Weight::NORMAL).is_some()
}

#[cfg(unix)]
fn install(fonts: &mut egui::FontDefinitions) {
    let db = database();
    let mut loaded = std::collections::HashSet::new();
    for (name, families, weight) in [
        ("sans", LATIN, Weight::NORMAL),
        ("sans-b", LATIN, Weight::BOLD),
        (
            "mono",
            &["Menlo", "DejaVu Sans Mono", "Liberation Mono"],
            Weight::NORMAL,
        ),
        ("ko", KOREAN, Weight::NORMAL),
        ("ko-b", KOREAN, Weight::BOLD),
        ("jp", JAPANESE, Weight::NORMAL),
        (
            "zh",
            &["PingFang SC", "Noto Sans CJK SC", "Noto Sans SC"],
            Weight::NORMAL,
        ),
    ] {
        let Some(id) = find(&db, families, weight) else {
            continue;
        };
        // Noto CJK collections share coverage across language variants. Retain
        // a single copy of each regular/bold file in the egui texture cache.
        if let Some((resvg::usvg::fontdb::Source::File(path), _)) = db.face_source(id) {
            if !loaded.insert((path, weight)) {
                continue;
            }
        }
        if let Some(data) = db.with_face_data(id, |bytes, index| {
            let mut data = egui::FontData::from_owned(bytes.to_vec());
            data.index = index;
            data
        }) {
            fonts.font_data.insert(name.into(), Arc::new(data));
        }
    }
}

#[cfg(windows)]
fn install(fonts: &mut egui::FontDefinitions) {
    use std::{fs, path::PathBuf};
    let folder =
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
            .join("Fonts");
    let mut install = |name: &str, file: &str, scale: f32| {
        if let Ok(bytes) = fs::read(folder.join(file)) {
            let mut data = egui::FontData::from_owned(bytes);
            data.tweak.scale = scale;
            fonts.font_data.insert(name.into(), Arc::new(data));
        }
    };
    for (name, file) in [
        ("sans", "segoeui.ttf"),
        ("sans-b", "segoeuib.ttf"),
        ("ko", "malgun.ttf"),
        ("ko-b", "malgunbd.ttf"),
        ("jp", "YuGothM.ttc"),
        ("zh", "msyh.ttc"),
        ("consolas", "consola.ttf"),
    ] {
        install(
            name,
            file,
            if matches!(name, "ko" | "ko-b") {
                0.92
            } else {
                1.
            },
        );
    }
    install("cascadia", "CascadiaMono.ttf", 1.);
    install("ko-mono", "malgun.ttf", 1.);
}

pub fn ui() -> egui::FontDefinitions {
    static FONTS: OnceLock<egui::FontDefinitions> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = egui::FontDefinitions::default();
            install(&mut fonts);
            let normal = FontFamily::Proportional;
            let bold = FontFamily::Name("bold".into());
            let mono = FontFamily::Monospace;
            // The CSS family list is resolved against the user's local fonts.
            for (family, preferred) in [
                (bold, vec!["sans-b", "ko-b", "sans", "ko", "jp", "zh"]),
                (normal, vec!["sans", "ko", "jp", "zh"]),
                (
                    mono,
                    vec!["mono", "cascadia", "consolas", "ko-mono", "ko", "jp", "zh"],
                ),
            ] {
                let mut stack = preferred
                    .into_iter()
                    .filter(|n| fonts.font_data.contains_key(*n))
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                stack.extend(
                    fonts
                        .families
                        .get(&family)
                        .unwrap_or(&fonts.families[&FontFamily::Proportional])
                        .clone(),
                );
                fonts.families.insert(family, stack);
            }
            fonts
        })
        .clone()
}

#[cfg(test)]
#[test]
fn installed_cjk_fonts_reach_editor_reader_and_code() {
    let ctx = egui::Context::default();
    ctx.set_fonts(ui());
    let mut text = String::from("Tora");
    if has_korean() {
        text.push_str("문서");
    }
    if find(&database(), JAPANESE, Weight::NORMAL).is_some() {
        text.push_str("日本語");
    }
    let _ = ctx.run(Default::default(), |ctx| {
        ctx.fonts(|fonts| {
            for family in [
                FontFamily::Proportional,
                FontFamily::Name("bold".into()),
                FontFamily::Monospace,
            ] {
                assert!(fonts.has_glyphs(&egui::FontId::new(15., family), &text));
            }
        });
    });
}
