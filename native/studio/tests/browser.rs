#![cfg(not(target_arch = "wasm32"))]
#[path = "support/local.rs"]
mod local;
#[path = "support/reader.rs"]
mod reader;
mod support;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use support::{Browser, Server};
use tora_core::{compile, Files};

fn site() -> (tempfile::TempDir, Server) {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("index.html"),
        r#"<link rel="icon" href="data:,"><h1>Guide</h1>"#,
    )
    .unwrap();
    let studio = env::var_os("TORA_STUDIO_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results/studio"));
    let server = Server::start(root.path(), Some(&studio));
    (root, server)
}
fn run(browser: &mut Browser, body: &str) -> Value {
    let helper = r#"(async()=>{
      const $ = selector=>document.querySelector(selector)
      const wait = async (predicate, name) => {
        const end=performance.now()+30000
        while (!predicate()) {
          if (performance.now()>end) throw Error(name+' · '+document.body.innerText.slice(0,1000))
          await new Promise(r=>setTimeout(r,60))
        }
      }
      const preview = selector => $('iframe:not(.loading)')?.contentDocument?.querySelector(selector)
      const api = (...args)=>window.toraStudio.api(...args)
      await wait(()=>document.querySelectorAll('#studio-templates input').length===7,'template shelf')
    "#;
    browser.eval(&[helper, body, "})()"].concat())
}
#[test]
#[ignore = "requires built Studio, TORA_CHROMIUM and TORA_SERVER"]
fn hosted_worker_stores_templates_locally_and_exports_buildable_sources() {
    let (_site, server) = site();
    let url = format!("{}studio/", server.url);
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":860,"deviceScaleFactor":1,"mobile":false}),
    );
    browser.navigate(&url);
    // Go through the shipped shelf, Studio Worker, Rust compiler and srcdoc
    // frame, then follow a real documentation link within the editor.
    let state = run(
        &mut browser,
        r##"
      $('#studio-create [name=title]').value='Atlas'
      $('#studio-create [name=locale]').value='en'
      $('#studio-templates [value=web]').checked=true
      $('#studio-create').requestSubmit()
      await wait(()=>preview('h1')?.textContent==='Join a workspace','preview')
      if (preview('h1').ownerDocument.styleSheets.length<2) throw Error('missing preview sheets')
      preview('#kd-content a[href*="roles"]').click()
      await wait(()=>preview('h1')?.textContent==='Workspace roles','navigation')
      $('#add').click()
      const title=$('#new [name=title]')
      title.value='Install'
      title.dispatchEvent(new Event('input',{bubbles:true}))
      if ($('#new [name=name]').value!=='docs/install.md') throw Error('page slug')
      $('#new .primary').click()
      await wait(()=>preview('h1')?.textContent==='Install','new page')
      const doc='# Install\n\n## Next {#next}\n\n~~~mermaid\nflowchart LR\nA --> B\n~~~\n'
      $('#source').value=doc
      $('#source').dispatchEvent(new Event('input',{bubbles:true}))
      await wait(()=>preview('svg.md-svg'),'diagram')
      $('#views [data-view=live]').click()
      await wait(()=>preview('[data-tora-block=figure]'),'live block')
      preview('[data-tora-block=figure]').click()
      await wait(()=>preview('.tora-inline'),'inline editor')
      const inline=preview('.tora-inline')
      if (inline.value!=='~~~mermaid\nflowchart LR\nA --> B\n~~~') throw Error('wrong source range')
      inline.value=inline.value.replace('A --> B','A --> C')
      inline.dispatchEvent(new Event('input',{bubbles:true}))
      await wait(()=>$('#live-state').textContent.includes('저장됨'),'auto-save')
      await wait(()=>$('#source').value.includes('A --> C'),'changed diagram')
      const page=await api('read',{file:'docs/install.md'})
      if (!page.text.includes('A --> C')) throw Error('saved source')
      return {page,active:(await api('workspaces')).active}
    "##,
    );
    assert!(state["page"]["text"].as_str().unwrap().contains("A --> C"));

    // Two isolated JS workers sharing the same IndexedDB database: an old
    // revision cannot overwrite a newer save from a different tab.
    let first = browser.new_tab();
    browser.navigate(&url);
    let old = run(
        &mut browser,
        r#"
      const page=await api('read',{file:'docs/install.md'})
      await api('save',{...page,text:page.text+'\nSaved in another tab.'})
      return page
    "#,
    );
    assert_eq!(old, state["page"]);
    let second = browser.select(first);
    let status = run(
        &mut browser,
        &format!(
            r#"
      try {{await api('save',{});return 200}} catch(e){{return e.status}}
    "#,
            state["page"]
        ),
    );
    assert_eq!(status, 409);

    let exported = run(
        &mut browser,
        r#"
      let menu=await api('projects')
      for (const template of ['blank','web','game','sdk','plain','desktop','interactive']) {
        menu=await api('project',{op:'create',path:template,template,label:'Child '+template,version:menu.version})
        const file=await api('read',{project:template,file:'docs/index.md'})
        const draft=await api('preview',{...file,project:template})
        if (!draft.html.includes('id="kd-content"')) throw Error('preview '+template)
      }
      const menu2=await api('project',{op:'remove',path:'plain',version:menu.version})
      if (!menu2.candidates.some(c=>c.path==='plain')) throw Error('detached files lost')
      const zip=await api('export')
      const next=await api('start',{title:'새 위키'})
      return {name:zip.name,bytes:Array.from(zip.bytes),next:next.active}
    "#,
    );
    assert_eq!(exported["name"], "Atlas.zip");
    assert_ne!(exported["next"], state["active"]);
    let bytes: Vec<u8> = serde_json::from_value(exported["bytes"].clone()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut files = Files::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        files.insert(entry.name().to_owned(), data);
    }
    assert!(!files.contains_key("plain/tora.yml"));
    assert!(std::str::from_utf8(&files["docs/install.md"])
        .unwrap()
        .contains("Saved in another tab."));
    let built = compile(&files, &Default::default()).unwrap();
    for file in [
        "install/index.html",
        "roles/index.html",
        "blank/index.html",
        "web/index.html",
        "game/index.html",
        "sdk/index.html",
        "desktop/index.html",
        "interactive/index.html",
    ] {
        assert!(built.files.contains_key(file), "{file}");
    }
    browser.select(second);
    assert_eq!(
        run(&mut browser, "return (await api('workspaces')).active"),
        state["active"]
    );
    assert!(
        browser
            .requests
            .iter()
            .all(|q| q.starts_with(&format!("GET {}", server.url))),
        "{:?}",
        browser.requests
    );
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}

#[test]
#[ignore = "requires built Studio, TORA_CHROMIUM and TORA_SERVER"]
fn hosted_interactive_template_updates_in_preview_and_exports_a_standalone_project() {
    let (_site, server) = site();
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":880,"deviceScaleFactor":1,"mobile":false}),
    );
    browser.navigate(&format!("{}studio/", server.url));
    let data = run(
        &mut browser,
        r##"
      $('#studio-create [name=title]').value='Frame lab'
      $('#studio-create [name=locale]').value='ja'
      $('#studio-templates [value=interactive]').click()
      $('#studio-create').requestSubmit()
      const field = name => preview('.tc-panel [data-field="'+name+'"]')
      const done = id => preview('#kd-tutorial [data-step="'+id+'"]')?.dataset.done === 'true'
      await wait(()=>field('width')?.value==='1280', 'interactive preview')
      if (preview('.tc-head, .tc-practice, .kt-progress button')) throw Error('unexpected preview controls')
      if (field('samples').getAttribute('aria-label')!=='サンプル数') throw Error('localized labels')
      const source=$('#source')
      source.value=source.value.replace('width: 1280','width: 960')
      source.dispatchEvent(new Event('input',{bubbles:true}))
      await wait(()=>field('width')?.value==='960' && $('#state').textContent.includes('저장됨'), 'edited initial value')
      const samples=field('samples')
      samples.value='99'
      for(const e of ['input','change']) samples.dispatchEvent(new Event(e,{bubbles:true}))
      await wait(()=>samples.value==='8' && done('limit') && !done('resolution'),'adjusted count')
      preview('.tc-actions button').click()
      await wait(()=>done('resolution') && done('limit') && !preview('.tc-row[data-focus]'),'exercise finished')
      if(field('width').value!=='1920'||field('height').value!=='1080') throw Error('preset dimensions')
      if(preview('.tc-results > div:last-child output')?.textContent!=='16588800') throw Error('sample total')
      samples.value='2'
      samples.dispatchEvent(new Event('change',{bubbles:true}))
      await wait(()=>!done('limit') && !done('resolution'),'exercise reopens')
      const zip=await api('export')
      return Array.from(zip.bytes)
    "##,
    );
    let bytes: Vec<u8> = serde_json::from_value(data).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut files = Files::new();
    for path in [
        "docs/index.md",
        "tora.yml",
        "components/frame-inspector.yml",
    ] {
        let mut content = Vec::new();
        zip.by_name(path)
            .unwrap()
            .read_to_end(&mut content)
            .unwrap();
        files.insert(path.into(), content);
    }
    assert!(std::str::from_utf8(&files["docs/index.md"])
        .unwrap()
        .contains("width: 960, height: 720"));
    let out = compile(
        &files,
        &tora_core::Options {
            help: true,
            ..Default::default()
        },
    )
    .unwrap();
    let html = std::str::from_utf8(&out.files["index.html"]).unwrap();
    assert!(html.contains("data-tora-panel=") && html.contains("サンプル数"));
    assert!(
        browser
            .requests
            .iter()
            .all(|r| r.starts_with(&format!("GET {}", server.url))),
        "{:?}",
        browser.requests
    );
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}

#[test]
#[ignore = "requires built Studio, TORA_CHROMIUM and TORA_SERVER"]
fn editor_controls_fit_and_drawer_respects_reduced_motion() {
    let (_site, server) = site();
    let mut browser = Browser::start();
    browser.navigate(&format!("{}studio/", server.url));
    run(
        &mut browser,
        r#"
      const selected=getComputedStyle($('#studio-templates input:checked').closest('label'))
      const other=getComputedStyle($('#studio-templates input:not(:checked)').closest('label'))
      if (selected.backgroundColor===other.backgroundColor || selected.borderColor!==other.borderColor ||
          selected.boxShadow!=='none') throw Error('template selection should use a soft fill')
      $('#studio-create [name=title]').value='한글 문서'.repeat(16)
      $('#studio-create').requestSubmit()
      await wait(()=>!$('#workspace').hidden && $('#state').textContent==='저장됨','editor ready')
    "#,
    );
    for width in [1440, 1024, 791, 701, 481, 401, 390, 320] {
        let motion = if width == 320 {
            "reduce"
        } else {
            "no-preference"
        };
        let height = if width == 701 { 320 } else { 800 };
        browser.call(
            "Emulation.setEmulatedMedia",
            json!({"features":[{"name":"prefers-reduced-motion","value":motion}]}),
        );
        browser.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":height,"deviceScaleFactor":1,"mobile":false}),
        );
        run(
            &mut browser,
            r#"
          await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)))
          const fits = selector => {
            const el=$(selector)
            if (!el.clientWidth || el.scrollWidth > el.clientWidth + 1)
              throw Error(selector+' overflow at '+innerWidth)
          }
          for (const selector of ['header','.identity','#views','header .actions','#write .bar']) fits(selector)
          const mobile=innerWidth<1024
          if (mobile) $('#toggle').click()
          if ($('#library').hidden || $('main').inert!==mobile || !$('#files').clientHeight)
            throw Error('unusable file list at '+innerWidth)
          if (Math.abs($('#library').getBoundingClientRect().top - $('header').getBoundingClientRect().bottom)>1)
            throw Error('drawer offset at '+innerWidth)
          $('#filter').focus()
          if (getComputedStyle($('.filter')).outlineStyle==='none') throw Error('file search focus')
          const reduced=matchMedia('(prefers-reduced-motion: reduce)').matches
          $('#add').click()
          if (!$('#new').open) throw Error('new page dialog')
          fits('#new')
          for (const id of ['#library','#new']) {
            if ((getComputedStyle($(id)).animationName==='none')!==reduced)
              throw Error('motion preference for '+id)
          }
          $('#new [data-cancel]').click()
          if (mobile) {
            $('#shade').click()
            if (!$('#library').inert || $('main').inert) throw Error('drawer focus after close')
          }
        "#,
        );
    }
}

#[test]
#[ignore = "requires built Studio, TORA_CHROMIUM and TORA_SERVER"]
fn narrow_korean_layout_saves_and_restores_on_mobile() {
    let (_site, server) = site();
    let mut browser = Browser::start();
    let url = format!("{}studio/", server.url);
    browser.call(
        "Emulation.setTouchEmulationEnabled",
        json!({"enabled":true}),
    );
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":320,"height":860,"deviceScaleFactor":1,"mobile":true}),
    );
    browser.navigate(&url);
    let text = run(
        &mut browser,
        r#"
      if ($('#studio-shelf').scrollWidth>innerWidth+1)throw Error('shelf overflow')
      $('#studio-create [name=title]').value='한글 문서'
      $('#studio-create').requestSubmit()
      await wait(()=>$('#choose-wiki')?.textContent.includes('한글 문서')&&$('#state').textContent==='저장됨','new mobile wiki')
      $('#source').focus()
      if (getComputedStyle($('#source')).outlineStyle==='none') throw Error('editor focus')
      if ($('#tools button').offsetHeight<40) throw Error('touch toolbar target')
      const doc='# 첫 화면\n\n한글 내용 🦀'
      $('#source').value=doc
      $('#source').dispatchEvent(new Event('input',{bubbles:true}))
      $('#save').click()
      if (!$('#save:disabled[aria-busy=true]')) throw Error('save in progress')
      await wait(()=>$('#state').textContent.includes('저장됨'),'mobile save')
      if (!$('#save:disabled[data-complete]:not([aria-busy])')) throw Error('save confirmation')
      const click=HTMLAnchorElement.prototype.click
      let archive=''
      try {
        HTMLAnchorElement.prototype.click=function(){archive=this.download}
        $('#export-wiki').click()
        if (!$('#export-wiki:disabled[aria-busy=true]') || $('#connection').textContent!=='ZIP 준비 중')
          throw Error('export in progress')
        await wait(()=>!$('#export-wiki').hasAttribute('aria-busy'),'archive prepared')
        if (!archive.endsWith('.zip') || !$('#export-wiki:enabled[data-complete]') || $('#connection').textContent!=='ZIP 준비됨')
          throw Error('export confirmation')
      } finally { HTMLAnchorElement.prototype.click=click }
      $('#views [data-view=read]').click()
      await wait(()=>preview('h1')?.textContent==='첫 화면','mobile preview')
      const layout=preview('.kd-layout'), gutter=parseFloat(getComputedStyle(layout).paddingLeft)
      if (Math.abs(preview('#kd-main').getBoundingClientRect().left-gutter)>1)
        throw Error('preview applies the page gutter twice')
      if (document.documentElement.scrollWidth>innerWidth+1) throw Error('mobile overflow')
      return (await api('read',{file:'docs/index.md'})).text
    "#,
    );
    assert_eq!(text, "# 첫 화면\n\n한글 내용 🦀");
    browser.navigate(&server.url);
    browser.navigate(&url);
    assert_eq!(
        run(
            &mut browser,
            "return (await api('read',{file:'docs/index.md'})).text"
        ),
        text
    );
    // Retain the v1 records saved by Studio before the compiler moved to
    // WASM. Seed the actual object stores independently of the new writer.
    let migrated = run(
        &mut browser,
        r#"
      await new Promise((resolve,reject)=>{
        const request=indexedDB.open('tora-studio',1)
        request.onerror=()=>reject(request.error)
        request.onsuccess=()=>{
          const db=request.result
          const tx=db.transaction(['workspaces','sources'],'readwrite')
          tx.oncomplete=()=>{db.close();resolve()}
          tx.onabort=()=>reject(tx.error)
          const info={id:'v1',title:'이전 문서',template:'blank',locale:'ko',updated:1}
          const bytes=s=>new TextEncoder().encode(s)
          tx.objectStore('workspaces').put(info,info.id)
          tx.objectStore('sources').put([
            ['tora.yml',bytes('schema: 1\ntitle: 이전 문서\nlocale: ko\n')],
            ['docs/index.md',bytes('# 이전 문서\n\n유지된 내용\n')]
          ],info.id)
        }
      })
      await api('open',{id:'v1'})
      const file=await api('read',{file:'docs/index.md'})
      if (!(await api('preview',file)).html.includes('유지된 내용')) throw Error('v1 preview')
      await api('save',{...file,text:file.text+'수정\n'})
      return (await api('read',{file:file.file})).text
    "#,
    );
    assert_eq!(migrated, "# 이전 문서\n\n유지된 내용\n수정\n");
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}
