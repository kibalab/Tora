//! Loopback-only editor. Always edit disposable sources.
use super::support::Browser;
use serde_json::json;
use std::{
    env, fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
};

struct Editor(Child);
impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn launch(project: &Path) -> (Editor, String) {
    let cli = env::var_os("TORA_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join(format!("tora{}", env::consts::EXE_SUFFIX))
        });
    let mut command = Command::new(cli);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut editor = Editor(
        command
            .arg("edit")
            .arg(project)
            .args(["--port", "0", "--file", "docs/roles.md"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("start tora edit (set TORA_CLI)"),
    );
    let mut lines = BufReader::new(editor.0.stdout.take().unwrap()).lines();
    let url = lines
        .by_ref()
        .map_while(Result::ok)
        .find(|line| line.starts_with("http://127.0.0.1:"))
        .expect("editor URL");
    thread::spawn(move || for _ in lines {});
    (editor, url)
}

#[test]
#[ignore = "requires TORA_CLI and TORA_CHROMIUM"]
fn translation_review_detects_source_changes_and_compares_editions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::create_dir_all(root.join("editions/v1/docs")).unwrap();
    fs::write(
        root.join("tora.yml"),
        "locale: en\nedition: v2\neditions: {v2: {label: Second}, v1: {label: First}}\n",
    )
    .unwrap();
    for (prefix, max) in [("", 8), ("editions/v1/", 16)] {
        fs::write(root.join(format!("{prefix}docs/index.md")), "# Guide").unwrap();
        fs::write(
            root.join(format!("{prefix}docs/roles.md")),
            format!("# Roles\n\nMaximum {max}.\n\nMore."),
        )
        .unwrap();
    }
    let (_editor, url) = launch(root);
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1280,"height":860,"mobile":false,"deviceScaleFactor":1}),
    );
    browser.navigate(&url);
    assert_eq!(browser.eval(include_str!("translations.js")), true);
    let translation = root.join("translations/ko/roles.md");
    assert_eq!(
        fs::read_to_string(translation).unwrap(),
        "# 역할\n\n최대 8."
    );
    let record = fs::read_to_string(root.join("translations/ko/roles.md.tora-source")).unwrap();
    assert!(record.contains("Maximum 8."));
    assert!(!record.contains("Maximum 4."));
}

#[test]
#[ignore = "requires TORA_CLI and TORA_CHROMIUM"]
fn cli_web_editor_opens_requested_page_and_preserves_external_changes() {
    let dir = tempfile::tempdir().unwrap();
    tora_editor_core::create(dir.path(), "web", "Team", "en").unwrap();
    let (_editor, url) = launch(dir.path());
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":860,"mobile":false,"deviceScaleFactor":1}),
    );
    browser.navigate(&url);
    let entry=browser.eval(r##"(async()=>{
      const $=s=>document.querySelector(s)
      const frame=s=>$('iframe:not(.loading)')?.contentDocument?.querySelector(s)
      const wait=async(f)=>{for(let i=0;i<400;i++){if(f())return;await new Promise(r=>setTimeout(r,50))}throw Error(document.body.innerText.slice(0,1500))}
      await wait(()=>frame('h1')?.textContent==='Workspace roles')
      if (!document.querySelector('meta[name=editor-key]')||window.toraStudio) throw Error('wrong editor mode')
      frame('#kd-content a[href*="#invite"]').click()
      await wait(()=>frame('h1')?.textContent==='Join a workspace')
      const doc='# 한글 문서\n\n## 안내 {#invite}\n\n한글과 일본어 かな 🦀\n'
      const source=$('#source')
      source.value=doc
      source.dispatchEvent(new Event('input',{bubbles:true}))
      $('#save').click()
      await wait(()=>frame('h1')?.textContent==='한글 문서'&&$('#state').textContent.includes('저장됨'))
      $('#views [data-view=live]').click()
      await wait(()=>frame('[data-tora-block=p]'))
      frame('[data-tora-block=p]').click()
      await wait(()=>frame('.tora-inline'))
      const inline=frame('.tora-inline')
      if(inline.value!=='한글과 일본어 かな 🦀') throw Error('mixed text source span')
      inline.value+=' 수정'
      inline.dispatchEvent(new Event('input',{bubbles:true}))
      inline.blur()
      await wait(()=>source.value.includes('수정')&&$('#live-state').textContent.includes('저장됨'))
      $('#views [data-view=split]').click()
      return source.value
    })()"##);
    let path = dir.path().join("docs/index.md");
    assert_eq!(
        entry,
        "# 한글 문서\n\n## 안내 {#invite}\n\n한글과 일본어 かな 🦀 수정\n"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), entry);
    // Make the buffer dirty before the file watcher can reload a clean document.
    // IME composition holds autosave until the external write has completed.
    let draft = browser.eval(
        r##"(()=>{
      const source=document.getElementById('source')
      source.dispatchEvent(new Event('compositionstart',{bubbles:true}))
      source.value+='\nAnother draft'
      source.dispatchEvent(new Event('input',{bubbles:true}))
      return source.value
    })()"##,
    );
    assert_eq!(draft, format!("{}\nAnother draft", entry.as_str().unwrap()));
    let external = "# External edit\n\n## 안내 {#invite}\n";
    fs::write(&path, external).unwrap();
    let conflict = browser.eval(
        r##"(async()=>{
      const source=document.getElementById('source')
      source.dispatchEvent(new Event('compositionend',{bubbles:true}))
      document.getElementById('save').click()
      for(let i=0;i<300;i++) {
        if(!document.getElementById('copy').hidden && document.getElementById('state').textContent==='외부 변경')return source.value
        await new Promise(r=>setTimeout(r,50))
      }
      throw Error('no external edit conflict: '+document.body.innerText.slice(0,1000))
    })()"##,
    );
    assert_eq!(conflict, draft);
    assert_eq!(fs::read_to_string(path).unwrap(), external);
}

#[test]
#[ignore = "requires TORA_CLI and TORA_CHROMIUM"]
fn nested_navigation_editor_keeps_folders_and_opens_filtered_paths() {
    let dir = tempfile::tempdir().unwrap();
    tora_editor_core::create(dir.path(), "web", "Team", "en").unwrap();
    fs::create_dir_all(dir.path().join("docs/dev/network")).unwrap();
    fs::write(dir.path().join("docs/dev/network/rpc.md"), "# RPC").unwrap();
    let (_editor, url) = launch(dir.path());
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":860,"mobile":false,"deviceScaleFactor":1}),
    );
    browser.navigate(&url);
    let state=browser.eval(r#"(async()=>{
        const $=s=>document.querySelector(s)
        const wait=async(f)=>{for(let i=0;i<300;i++){if(f())return;await new Promise(r=>setTimeout(r,40))}throw Error(document.body.innerText.slice(0,500))}
        const branch=()=>$('#files summary[title="docs/dev"]').parentElement
        const rpc=()=>$('#files button[title="docs/dev/network/rpc.md"]')
        await wait(()=>rpc())
        branch().querySelector('summary').click()
        if (branch().open) throw Error('collapse')
        const filter=$('#filter')
        filter.value='network rpc'
        filter.dispatchEvent(new Event('input'))
        if (!rpc()?.getClientRects().length || !branch().open) throw Error('filter')
        rpc().click()
        await wait(()=>$('#path').textContent==='docs/dev/network/rpc.md')
        filter.value=''
        filter.dispatchEvent(new Event('input'))
        return [branch().open, rpc().getAttribute('aria-current'), $('#source').value]
    })()"#);
    assert_eq!(state, json!([true, "page", "# RPC"]));
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}

#[test]
#[ignore = "requires TORA_CLI and TORA_CHROMIUM"]
fn refresh_component_manifest_and_data_in_live_draft() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for folder in ["components", "docs", "shared"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    fs::write(root.join("tora.yml"),"title: User guide\ncomponents:\n  demo: {manifest: components/test.yml, permissions: [source]}\n").unwrap();
    fs::write(root.join("docs/index.md"), "# Hello").unwrap();
    let page = "# Roles\n\n:::demo\nsource: \"@shared/example.json\"\n:::\n";
    fs::write(root.join("docs/roles.md"), page).unwrap();
    let manifest = root.join("components/test.yml");
    let data = root.join("shared/example.json");
    let spec="version: 1\nneeds: [source]\ntitle: Frame\nfields:\n  samples: {type: integer, tab: Settings, value: 1, max: 8}\n";
    fs::write(&manifest, spec).unwrap();
    fs::write(&data, r#"{"values":{"samples":2}}"#).unwrap();
    let (_editor, url) = launch(root);
    let mut browser = Browser::start();
    browser.navigate(&url);
    let poll = |browser: &mut Browser, check: &str| {
        let js = r##"(async()=>{
            const $=s=>document.querySelector(s)
            const frame=s=>$('iframe:not(.loading)')?.contentDocument?.querySelector(s)
            const sample=()=>frame('[data-field=samples]')
            for(let i=0;i<300;i++){
                if(TEST)return $('#source').value
                await new Promise(r=>setTimeout(r,50))
            }
            throw Error(document.body.innerText.slice(0,600)+' · '+frame('.tc-panel')?.textContent)
        })()"##
            .replace("TEST", check);
        assert_eq!(browser.eval(&js), page);
    };
    poll(
        &mut browser,
        "sample()?.value==='2' && sample().offsetHeight > 0 && !frame('.tc-tabs, .tc-panel button')",
    );
    fs::write(&manifest, spec.replace("Frame", "Updated frame")).unwrap();
    poll(
        &mut browser,
        "frame('.tc-panel')?.getAttribute('aria-label')==='Updated frame' && !frame('.tc-head')",
    );
    fs::write(&data, r#"{"values":{"samples":99}}"#).unwrap();
    poll(&mut browser, "sample()?.value==='8'");
    fs::write(&data, r#"{"values":{"samples":3}}"#).unwrap();
    poll(&mut browser, "sample()?.value==='3'");
    assert_eq!(
        fs::read_to_string(root.join("docs/roles.md")).unwrap(),
        page
    );
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}
