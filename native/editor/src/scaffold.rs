//! Local creation wizard. A staged import is checked with the same compiler
//! that serves the finished site before any destination files are created.
use super::*;
use disk::{destination, local_path};
use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};

mod import;

#[derive(Default, Debug, Clone)]
pub struct CreateOptions {
    pub template: Option<String>,
    pub title: Option<String>,
    pub locale: Option<String>,
    pub from: Option<PathBuf>,
    pub wizard: bool,
    pub yes: bool,
}
fn ask<T>(label: &str, fallback: &str, parse: impl Fn(&str) -> Result<T>) -> Result<T> {
    loop {
        print!("{label}");
        if !fallback.is_empty() {
            print!(" [{fallback}]");
        }
        print!(" › ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Err(Error::bad("입력이 끝나 문서를 만들지 않았습니다."));
        }
        let answer = if line.trim().is_empty() {
            fallback
        } else {
            line.trim()
        };
        match parse(answer) {
            Ok(value) => return Ok(value),
            Err(e) => println!("  {e}"),
        }
    }
}
fn wizard(target: Option<&Path>, options: &mut CreateOptions) -> Result<Option<PathBuf>> {
    let catalog = templates();
    let choices: Vec<_> = catalog
        .as_object()
        .unwrap()
        .keys()
        .filter(|name| name.as_str() != "blank")
        .collect();
    println!("\nTora · 새 프로젝트\n");
    if options.template.is_none() && options.from.is_none() {
        for (i, name) in choices.iter().enumerate() {
            let row = &catalog[*name];
            println!(
                "  {}  {}  ·  {}",
                i + 1,
                row[0].as_str().unwrap(),
                row[2].as_str().unwrap()
            );
        }
        println!(
            "  {}  가져오기  ·  기존 Markdown 파일 또는 폴더",
            choices.len() + 1
        );
        let choice = ask("\n템플릿 번호 또는 이름", "1", |s| {
            if s == "import" || s == (choices.len() + 1).to_string() {
                return Ok("import".to_owned());
            }
            if let Some(name) = s
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .and_then(|n| choices.get(n))
            {
                return Ok((*name).clone());
            }
            if catalog.get(s).is_some() {
                return Ok(s.to_owned());
            }
            Err(Error::bad("템플릿을 선택하세요."))
        })?;
        if choice == "import" {
            options.from = Some(ask("원본 파일 또는 폴더", "", |s| {
                let path = local_path(Path::new(s))?;
                if !path.exists() {
                    return Err(Error::bad("원본 경로를 확인하세요."));
                }
                Ok(path)
            })?);
        } else {
            options.template = Some(choice);
        }
    }
    let template = options.template.as_deref().unwrap_or("plain");
    let folder = match target {
        Some(path) => destination(path)?,
        None => ask("프로젝트 폴더", "manual", |s| {
            destination(Path::new(s))
        })?,
    };
    if options.title.is_none() {
        let default = folder
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Tora");
        options.title = Some(ask("사이트 이름", default, |s| {
            if s.trim().is_empty() || s.chars().any(|c| c < ' ') {
                return Err(Error::bad("프로젝트 이름을 한 줄로 입력하세요."));
            }
            Ok(s.trim().to_owned())
        })?);
    }
    if options.locale.is_none() {
        options.locale = Some(ask("기본 문서 언어", "ko", normalize_locale)?);
    }
    let kind = if options.from.is_some() {
        "가져오기"
    } else {
        catalog[template][0]
            .as_str()
            .ok_or_else(|| Error::bad("템플릿을 선택하세요."))?
    };
    println!(
        "\n  {} · {kind} · {}",
        options.title.as_deref().unwrap(),
        options.locale.as_deref().unwrap()
    );
    if let Some(path) = &options.from {
        println!("  {}에서 문서와 연결된 자료를 복사합니다.", path.display());
    }
    println!(
        "  {}\n  docs/ 와 tora.yml을 새로 만듭니다.",
        folder.display()
    );
    if template == "interactive" {
        println!(
            "  {}에 실습 컴포넌트를 만듭니다.",
            templates::INSPECTOR_FILE
        );
    }
    println!();
    let yes = ask("이대로 만들까요?", "Y/n", |s| {
        match s.to_ascii_lowercase().as_str() {
            "y/n" | "y" | "yes" | "네" | "예" => Ok(true),
            "n" | "no" | "아니오" | "아니요" => Ok(false),
            _ => Err(Error::bad("Y 또는 N을 입력하세요.")),
        }
    })?;
    Ok(yes.then_some(folder))
}
pub fn run_create(
    target: Option<&Path>,
    mut options: CreateOptions,
    check: &dyn Fn(&Path) -> std::result::Result<usize, String>,
) -> Result<()> {
    let interactive = !options.yes
        && (options.wizard
            || (io::stdin().is_terminal()
                && options.template.is_none()
                && options.from.is_none()
                && options.title.is_none()
                && options.locale.is_none()));
    let folder = if interactive {
        let Some(folder) = wizard(target, &mut options)? else {
            println!("취소했습니다. 파일을 만들지 않았습니다.");
            return Ok(());
        };
        folder
    } else {
        destination(target.unwrap_or_else(|| Path::new(".")))?
    };
    let template = options.template.as_deref().unwrap_or("plain");
    let title = options
        .title
        .as_deref()
        .or_else(|| folder.file_name().and_then(|s| s.to_str()))
        .unwrap_or("Tora");
    let locale = normalize_locale(options.locale.as_deref().unwrap_or("ko"))?;
    let mut files = if options.from.is_some() {
        starter_for_import(template, title, &locale)?
    } else {
        starter(template, title, &locale)?
    };
    let imported = options
        .from
        .as_deref()
        .map(|from| import::markdown(&mut files, from, title))
        .transpose()?;
    let stage = tempfile::Builder::new().prefix("tora-create-").tempdir()?;
    publish(stage.path(), &files)?;
    let count = check(stage.path()).map_err(|e| {
        e.replace(
            &format!("{}{}", stage.path().display(), std::path::MAIN_SEPARATOR),
            "",
        )
    })?;
    publish(&folder, &files)?;
    println!("Tora · {title} ({locale}) · 문서 {count}개 생성 및 빌드 확인");
    if let Some((pages, assets)) = imported {
        println!("가져온 문서 {pages}개 · 연결된 자료 {assets}개");
    } else if !matches!(locale.split('-').next(), Some("ko" | "en"))
        && !(template == "interactive" && locale.split('-').next() == Some("ja"))
    {
        println!("예제 본문은 영어입니다. 지정한 언어에 맞게 편집하세요.");
    }
    println!(
        "첫 페이지  {}",
        folder.join("docs").join("index.md").display()
    );
    println!("사이트 설정  {}", folder.join("tora.yml").display());
    println!("프로젝트 폴더에서 tora edit으로 웹 편집기를 열거나 tora dev로 미리 보세요.");
    Ok(())
}
