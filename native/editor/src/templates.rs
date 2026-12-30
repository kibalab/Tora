use super::*;

pub(crate) const INSPECTOR_FILE: &str = "components/frame-inspector.yml";

pub fn templates() -> Value {
    json!({
      "blank":["빈 문서","Blank","위키 이름과 빈 페이지 한 장"],
      "plain":["일반 안내서", "Guide", "한 장으로 끝나는 이용 안내"],
      "web":["웹 서비스", "Web service", "구성원 초대와 권한 관리"],
      "desktop":["데스크톱 앱", "Desktop app", "운영체제와 CPU별 설치 안내"],
      "game":["게임 플러그인", "Game plugin", "플레이어와 서버 운영자별 명령어"],
      "sdk":["SDK", "SDK", "JavaScript와 Python 코드 예제"],
      "interactive":["인터랙티브 실습","Interactive tutorial","프레임 설정을 조작하고 결과 확인"]
    })
}

pub fn normalize_locale(locale: &str) -> Result<String> {
    let invalid =
        || Error::bad("언어 코드를 확인하세요. 예를 들어 ko, en, en-US를 사용할 수 있습니다.");
    let s = locale.trim();
    if s.contains('_') {
        return Err(invalid());
    }
    s.parse::<icu_locale_core::Locale>()
        .map(|lang| lang.to_string())
        .map_err(|_| invalid())
}

pub(crate) fn literal(name: &str) -> String {
    let mut title = String::new();
    for c in name.chars() {
        if "\\`*_[]{}<>#&!~|".contains(c) {
            title.push('\\');
        }
        title.push(c);
    }
    title
}

pub fn starter(template: &str, title: &str, locale: &str) -> Result<Files> {
    generate(template, title, locale, false)
}
pub fn starter_for_import(template: &str, title: &str, locale: &str) -> Result<Files> {
    generate(template, title, locale, true)
}

fn generate(template: &str, title: &str, locale: &str, importing: bool) -> Result<Files> {
    if title.trim().is_empty() || title.chars().any(|c| c < ' ') {
        return Err(Error::bad("프로젝트 이름을 한 줄로 입력하세요."));
    }
    let title = title.trim();
    let locale = normalize_locale(locale)?;
    let korean = locale.split('-').next() == Some("ko");
    let t = |ko: &'static str, en: &'static str| if korean { ko } else { en };
    let mut c = json!({"schema":1,"title":title,"locale":locale});
    let mut pages = Files::new();
    macro_rules! example {
        ($name:literal) => {
            t(
                include_str!(concat!("../templates/ko/", $name, ".md")),
                include_str!(concat!("../templates/en/", $name, ".md")),
            )
        };
    }
    let audience = |id: &str, first: &str, key: &str, second: &str| json!({"label":t("독자","Reader"),"scope":"page","default":id,"options":{(id):{"label":first},(key):{"label":second}}});
    let page = match template {
        "blank" => format!("# {}", literal(title)),
        "plain" => example!("plain").into(),
        "web" => {
            c["axes"]["audience"] = audience(
                "member",
                t("구성원", "Member"),
                "admin",
                t("관리자", "Admin"),
            );
            pages.insert(
                "docs/roles.md".into(),
                example!("web-roles").as_bytes().to_vec(),
            );
            example!("web").into()
        }
        "desktop" => {
            c["axes"] = json!({
                "os":{"label":t("운영체제","Platform"),"scope":"page","default":"windows","options":{
                    "windows":{"label":"Windows"},"macos":{"label":"macOS"}
                }},
                "cpu":{"label":t("프로세서","Processor"),"scope":"block","dependsOn":["os"],"options":{
                    "x64":{"label":"x64","when":{"os":"windows"}},
                    "arm64":{"label":"ARM64","when":{"os":"windows"}},
                    "universal":{"label":"Universal","when":{"os":"macos"}}
                }}
            });
            example!("desktop").into()
        }
        "game" => {
            c["axes"]["audience"] = audience(
                "player",
                t("플레이어", "Player"),
                "operator",
                t("서버 운영자", "Server operator"),
            );
            example!("game").into()
        }
        "interactive" => {
            c["components"]["frame-inspector"] = json!({
                "manifest": INSPECTOR_FILE,
                "permissions": ["compute", "tutorial"]
            });
            if locale.split('-').next() == Some("ja") {
                include_str!("../templates/ja/interactive.md").into()
            } else {
                example!("interactive").into()
            }
        }
        "sdk" => {
            if importing {
                c["axes"]["tool"] = json!({"label":t("설치 도구","Install with"),"scope":"block","dependsOn":["example"],"default":"npm","options":{
                    "npm":{"label":"npm","when":{"example":"js"}},"pnpm":{"label":"pnpm","when":{"example":"js"}},
                    "yarn":{"label":"Yarn","when":{"example":"js"}},"bun":{"label":"Bun","when":{"example":"js"}},
                    "pip":{"label":"pip","when":{"example":"py"}}
                }});
            }
            c["axes"]["example"] = json!({"label":t("예제 언어","Examples"),"scope":"page","default":"js","options":{
                "js":{"label":"JavaScript"},"py":{"label":"Python"}
            }});
            example!("sdk").into()
        }
        _ => return Err(Error::bad("템플릿을 선택하세요.")),
    };
    if importing {
        pages.clear();
    } else {
        pages.insert("docs/index.md".into(), page.into_bytes());
    }
    if template == "interactive" {
        let mut manifest = include_str!("../templates/frame-inspector.yml").to_owned();
        // Retain translated labels when a project uses e.g. ko-KR or ja-JP.
        if let Some((base @ ("ko" | "ja"), _)) = locale.split_once('-') {
            manifest = manifest.replace(&format!("{base}: "), &format!("{locale}: "));
        }
        pages.insert(INSPECTOR_FILE.into(), manifest.into_bytes());
    }
    for content in pages.values_mut() {
        let s = text(content)?.replace("\r\n", "\n");
        *content = format!("{}\n", s.trim_end()).into_bytes();
    }
    let settings = serde_yaml_ng::to_string(&c).map_err(|e| e.to_string())?;
    config(&settings)?;
    pages.insert("tora.yml".to_owned(), settings.into_bytes());
    Ok(pages)
}
