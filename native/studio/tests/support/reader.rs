use super::support::{Browser, Server};
use serde_json::{json, Value};
use std::path::Path;

fn run(browser: &mut Browser, script: &str) -> Value {
    let common = r#"(async()=>{
      const $=selector=>document.querySelector(selector)
      const all=selector=>Array.from(document.querySelectorAll(selector))
      const visible=selector=>!!$(selector)?.getClientRects().length
      const wait=async (f,reason)=>{for(let i=0;i<400;i++){
        if(f())return
        await new Promise(r=>setTimeout(r,50))
      }throw Error(reason+' '+document.body.innerText.slice(0,700))}
      await wait(()=>$('html.kd-ready'),'reader initialization')
      const frame=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))
    "#;
    browser.eval(&[common, script, "})()"].concat())
}

#[test]
#[ignore = "requires TORA_SERVER and TORA_CHROMIUM"]
fn guide_navigation_search_choices_progress_and_motion_in_three_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let site = temp.path().join("site");
    let compiled = tora_core::build(&root, &site, &Default::default()).unwrap();
    use tora_core::Source;
    let source = tora_core::Disk::new(&root).unwrap();
    let expected = source.documents("docs").unwrap().len();
    for locale in ["ko", "en", "ja"] {
        assert_eq!(
            compiled
                .pages
                .iter()
                .filter(|page| page["locale"] == locale)
                .count(),
            expected
        );
    }
    let server = Server::start(&site, None);
    let mut browser = Browser::start();
    let width = |browser: &mut Browser, px: u16| {
        browser.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":px,"height":860,"mobile":false,"deviceScaleFactor":1}),
        );
    };
    width(&mut browser, 1440);
    browser.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-color-scheme","value":"light"}]}),
    );
    browser.navigate(&server.url);
    let brand = run(
        &mut browser,
        r##"
      const logo=$('.kd-brand .tora-wordmark')
      return {
        paths:logo.querySelectorAll('path').length, label:$('.kd-brand').getAttribute('aria-label'),
        color:getComputedStyle(logo.querySelector('path')).fill,edition:$('.kd-edition')?.innerText,
        choices:all('.kd-projects,.kd-mobile-projects,[data-switch=edition]').length,
        langs:all('[data-switch=language] a').map(el=>el.textContent.trim())
      }
    "##,
    );
    assert_eq!(
        brand,
        json!({"paths":4,"label":"Tora","color":"rgb(17, 19, 23)","edition":format!("v{}",env!("CARGO_PKG_VERSION")),"choices":0,"langs":["한국어","English","日本語"]})
    );
    browser.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-color-scheme","value":"dark"}]}),
    );
    assert_eq!(
        run(
            &mut browser,
            r#"await wait(()=>$('html[data-theme=dark]'),'dark theme');return getComputedStyle($('.kd-brand path')).fill"#
        ),
        "rgb(246, 247, 248)"
    );
    browser.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-color-scheme","value":"light"}]}),
    );
    for px in [320, 390, 768, 781, 1024, 1120, 1440] {
        width(&mut browser, px);
        let shape = run(
            &mut browser,
            r#"
          await frame()
          const logo=$('.kd-brand .tora-wordmark').getBoundingClientRect()
          if (innerWidth>=781 && innerWidth<=1120) {
            const rail=$('.kd-rail').getBoundingClientRect()
            const main=$('#kd-main').getBoundingClientRect()
            if(rail.left!==30 || rail.width!==210 || main.left-rail.right!==38)
              throw Error('tablet grid '+JSON.stringify([rail,main]))
          }
          if(innerWidth>=390 && !visible('.kd-label')) throw Error('missing document label')
          const h2=getComputedStyle($('.prose h2'))
          if (parseFloat(h2.marginTop)>24 || parseFloat(h2.marginBottom)>8 ||
              parseFloat(getComputedStyle($('.prose')).lineHeight)<25)
            throw Error('article spacing or line height')
          if (innerWidth>=781) {
            const list=$('.kd-tree')
            list.scrollTop=list.scrollHeight
            if (list.getBoundingClientRect().top < $('.kd-nav-filter').getBoundingClientRect().bottom ||
                $('.kd-rail').scrollTop) throw Error('tree scrolled over filter')
            list.scrollTop=0
          }
          return [Math.abs(logo.width/logo.height-1495/544)<0.02, logo.height>=24,
            document.documentElement.scrollWidth<=document.documentElement.clientWidth+1]
        "#,
        );
        assert_eq!(shape, json!([true, true, true]), "reader viewport {px}");
    }
    width(&mut browser, 320);
    run(
        &mut browser,
        r#"
        await frame()
        const title=$('.prose h2 .kd-anchor')
        const original=title.textContent
        title.textContent='긴 소제목 안에 공백이 없는 경로와 소스 파일명이 있는 경우 '+ 'Directory'.repeat(10)
        const tools=title.nextElementSibling.getBoundingClientRect()
        const heading=title.parentElement.getBoundingClientRect()
        if (tools.left < title.getBoundingClientRect().right || tools.right>heading.right+1 ||
            Math.abs(tools.top+tools.height/2-heading.top-heading.height/2)>1) throw Error('detached heading tools')
        title.textContent=original
        const copy=$('.kd-code-bar .kd-copy')
        for(const el of [copy,$('.kd-code-bar summary'),...title.nextElementSibling.children]) {
          if (el.offsetWidth<44 || el.offsetHeight<44) throw Error('small mobile action '+el.outerHTML)
        }
        const saved=document.querySelector('.kd-code pre').textContent
        let copied=''
        Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async text=>{copied=text}}})
        copy.click()
        await wait(()=>copy.hasAttribute('data-copied'),'copy confirmation')
        copy.click()
        await frame()
        if (!copied.trim() || !saved.includes(copied.trim()) || !$('.kd-status').textContent ||
          copy.querySelector('use').getAttribute('href')!=='#kd-icon-check') throw Error('repeat copy')
        await wait(()=>!copy.hasAttribute('data-copied'),'copy confirmation expired')
        if (copy.querySelector('use').getAttribute('href')!=='#kd-icon-copy') throw Error('copy icon not restored')
        delete navigator.clipboard
        $('[data-drawer=rail]').click()
        const drawer=$('.kd-dialog[open]')
        drawer.querySelector('[data-close]').click()
        await wait(()=>!drawer.open,'drawer did not close')
        if (!$('.kd-layout > .kd-rail')) throw Error('navigation not restored after animation')
    "#,
    );
    width(&mut browser, 1440);
    run(
        &mut browser,
        r#"
      $('[data-search]').click()
      $('.ks-dismiss').click()
      const field=$('.kd-nav-filter input')
      field.focus()
      await frame()
      if (document.activeElement!==field) throw Error('old dialog stole filter focus')
      localStorage.setItem(JSON.stringify(['tora.saved','tora-guide','ko','current']),JSON.stringify([{id:'tutorial',section:'host',label:'실습',query:''}]))
      localStorage.setItem(JSON.stringify(['tora.tutorial','tora-guide','tutorial','ko','current']),JSON.stringify({prepare:1}))
    "#,
    );
    for (lang, prefix, title, axis) in [
        ("ko", "", "여러 프로젝트 구성", "운영체제"),
        ("en", "en/", "Multiple projects", "Operating system"),
        ("ja", "ja/", "複数のプロジェクトをまとめる", "OS"),
    ] {
        browser.navigate(&format!("{}{prefix}tutorial/", server.url));
        let tutorial = run(
            &mut browser,
            r#"
            if (!visible('.kt-progress button')) throw Error('missing manual progress reset')
            return [$('[data-save=host]')?.getAttribute('aria-pressed'),$('#kd-step-prepare input')?.checked]
        "#,
        );
        assert_eq!(tutorial, json!([(lang == "ko").to_string(), lang == "ko"]));
        browser.navigate(&format!(
            "{}{prefix}choices/?os=windows&cpu=arm64#installer",
            server.url
        ));
        let choices = run(
            &mut browser,
            r#"
          await wait(()=>visible('[data-case=arm64]'),'initial choices')
          const select=label=>all('[data-control=os] button').find(b=>b.textContent.trim()===label).click()
          select('macOS')
          await wait(()=>visible('[data-case=universal]')&&!visible('[data-control=cpu]'),'macOS')
          select('Windows')
          await wait(()=>visible('[data-case=arm64]'),'Windows')
          return [document.documentElement.lang,$('[data-control=os]').getAttribute('aria-label')]
        "#,
        );
        assert_eq!(choices, json!([lang, axis]));
        let hits = run(
            &mut browser,
            &format!(
                r#"
          document.dispatchEvent(new KeyboardEvent('keydown',{{key:'k',ctrlKey:true,bubbles:true}}))
          await wait(()=>visible('.ks-dialog input[type=search]'),'search open')
          const query=$('.ks-dialog input[type=search]')
          query.value={}
          query.dispatchEvent(new Event('input',{{bubbles:true}}))
          await wait(()=>visible('.ks-row a[href*="projects/"]'),'translated search')
          return all('.ks-row a').map(a=>a.pathname)
        "#,
                json!(title)
            ),
        );
        let hits = hits.as_array().unwrap();
        assert!(hits.iter().any(|p| p == &format!("/{prefix}projects/")));
        assert!(hits.iter().all(|p| {
            let p = p.as_str().unwrap();
            if lang == "ko" {
                !p.starts_with("/ja/") && !p.starts_with("/en/")
            } else {
                p.starts_with(&format!("/{prefix}"))
            }
        }));
        width(&mut browser, 320);
        run(
            &mut browser,
            r#"
            await frame()
            const input=$('.ks-bar input')
            input.value=({ko:'문서',en:'project',ja:'プロジェクト'})[document.documentElement.lang]
            input.dispatchEvent(new Event('input'))
            const row=$('.ks-row:has(.ks-actions button)')
            if (!row) throw Error('missing search actions')
            const link=row.querySelector('.ks-link').getBoundingClientRect()
            const actions=row.querySelector('.ks-actions').getBoundingClientRect()
            if (link.right>actions.left+1 || link.bottom<=actions.top || $('.ks-scroll').scrollWidth>$('.ks-scroll').clientWidth+1)
              throw Error('actions should sit beside the result without overlap')
            for (const button of row.querySelectorAll('button')) {
              if (button.offsetWidth<44 || button.offsetHeight<44) throw Error('small search action')
            }
        "#,
        );
        width(&mut browser, 1440);
    }
    browser.navigate(&format!("{}diagrams/", server.url));
    run(
        &mut browser,
        r#"
      const figures=all('figure.kd-diagram')
      if (figures.length!==11||$('.kd-diagram-error')) throw Error('diagram count '+figures.length)
      for (const figure of figures) {
        const svg=figure.querySelector('svg.md-svg')
        if (!svg||!svg.getAttribute('aria-label')||!svg.viewBox.baseVal.width) throw Error('diagram layout')
      }
      const source=figures[0].querySelector('.kd-diagram-source summary')
      source.click()
      if(visible('figure.kd-diagram .md-svg'))throw Error('diagram source toggle')
      source.click()
      $('[data-diagram-expand]').click()
      const dialog=$('.kd-canvas-dialog[open]')
      const scale=()=>parseInt(dialog.querySelector('output').textContent,10)
      const initial=scale()
      dialog.dispatchEvent(new KeyboardEvent('keydown',{key:'+'}))
      if(!(scale()>initial))throw Error('diagram zoom')
      dialog.dispatchEvent(new KeyboardEvent('keydown',{key:'0'}))
      if(scale()!==initial)throw Error('diagram reset')
      dialog.close()
    "#,
    );
    browser.call("Page.addScriptToEvaluateOnNewDocument",json!({"source":r#"
      window.motionLog=[]
      document.addEventListener('animationstart',e=>window.motionLog.push([e.target,e.animationName]))
    "#}));
    browser.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-reduced-motion","value":"no-preference"}]}),
    );
    browser.navigate(&format!("{}projects/", server.url));
    run(
        &mut browser,
        r#"
      const seen=(selector,animation)=>motionLog.some(([el,name])=>name===animation&&el.matches(selector))
      await wait(()=>seen('.kd-page-head','kd-arrive'),'article animation')
      $('.kd-switch summary').click()
      await wait(()=>seen('.kd-switch .kd-menu','kd-enter'),'language dropdown animation')
      $('.kd-switch summary').click()
      $('[data-search]').click()
      await wait(()=>seen('.ks-dialog','kd-enter'),'search dialog animation')
      $('.ks-dialog').close()
      const bar=$('.kd-progress')
      await wait(()=>!bar.hidden,'reading progress')
      for (const end of [1,0]) {
        const samples=[]
        scrollTo({top:end*document.documentElement.scrollHeight,behavior:'instant'})
        do {
          await new Promise(requestAnimationFrame)
          samples.push(new DOMMatrix(bar.style.transform).a)
        } while (samples.at(-1)!==end && samples.length<180)
        if (!samples.some(x=>x>0&&x<1)||samples.at(-1)!==end)throw Error('progress interpolation '+samples)
        if (samples.some((x,i)=>i&&(end?x<samples[i-1]:x>samples[i-1]))) throw Error('progress reversed')
      }
    "#,
    );
    browser.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-reduced-motion","value":"reduce"}]}),
    );
    assert_eq!(
        run(
            &mut browser,
            r#"
      scrollTo({top:document.documentElement.scrollHeight,behavior:'instant'})
      await frame()
      return new DOMMatrix($('.kd-progress').style.transform).a
    "#
        ),
        1.0
    );
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}

#[test]
#[ignore = "requires TORA_SERVER and TORA_CHROMIUM"]
fn nested_navigation_remembers_disclosures_and_filters_in_the_drawer() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let site = root.join("site");
    std::fs::create_dir_all(root.join("docs/developer/network")).unwrap();
    std::fs::create_dir_all(root.join("docs/developer/codec")).unwrap();
    std::fs::write(root.join("docs/index.md"), "# Start").unwrap();
    std::fs::write(root.join("docs/developer/network/rpc.md"), "# RPC").unwrap();
    std::fs::write(root.join("docs/developer/network/vars.md"), "# Variables").unwrap();
    std::fs::write(root.join("docs/developer/codec/shaders.md"), "# Shaders").unwrap();
    for i in 0..30 {
        std::fs::write(
            root.join(format!("docs/developer/network/entry-{i}.md")),
            format!("# Entry {i}"),
        )
        .unwrap();
    }
    tora_core::build(root, &site, &Default::default()).unwrap();
    let server = Server::start(&site, None);
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":860,"mobile":false,"deviceScaleFactor":1}),
    );
    browser.navigate(&server.url);
    let headings = run(
        &mut browser,
        r#"
        const titles=all('.kd-branch > summary')
        if (titles.length !== 3) throw Error('branch count')
        titles[0].click()
        await frame()
        if (titles[0].parentElement.open) throw Error('category still open')
        await wait(()=>!$('[data-page-id="developer/network/rpc"]').checkVisibility(),'hidden link still painted')
        return titles.map(el=>el.textContent.trim())
    "#,
    );
    assert_eq!(headings, json!(["developer", "codec", "network"]));
    browser.navigate(&server.url);
    assert_eq!(
        run(
            &mut browser,
            r#"
        if ($('.kd-branch').open) throw Error('lost collapse on reload')
        const input=$('.kd-nav-filter input')
        const clear=$('.kd-nav-filter button')
        if (!clear.hidden || !clear.getAttribute('aria-label')) throw Error('unexpected clear control')
        const filter=value=>{input.value=value;input.dispatchEvent(new Event("input"))}
        input.value='network'
        input.dispatchEvent(new InputEvent('input',{isComposing:true}))
        if ($('.kd-branch').open) throw Error('filtered during IME composition')
        input.dispatchEvent(new CompositionEvent('compositionend'))
        if (!$('.kd-branch').open || clear.hidden) throw Error('missing filter result or clear button')
        clear.focus()
        clear.click()
        if (input.value || !clear.hidden || document.activeElement!==input || $('.kd-branch').open)
          throw Error('clear did not restore focus and disclosures')
        filter('network rp')
        if (!visible('[data-page-id="developer/network/rpc"]') || visible('[data-page-id="developer/network/vars"]')) throw Error('filter page title')
        filter('codec')
        if (!visible('[data-page-id="developer/codec/shaders"]') || visible('[data-page-id="developer/network/vars"]')) throw Error('filter branch title')
        filter('absent')
        if (!visible('.kd-nav-empty')) throw Error('empty')
        filter('')
        return $('.kd-branch').open
    "#
        ),
        false
    );
    browser.navigate(&format!(
        "{}/developer/network/rpc/",
        server.url.trim_end_matches('/')
    ));
    assert_eq!(
        run(
            &mut browser,
            r#"
        const item=$('.kd-rail a[aria-current]')
        return [item.textContent.trim(),item.closest('details').open,$('.kd-branch').open]
    "#
        ),
        json!(["RPC", true, true])
    );
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":365,"height":700,"mobile":true,"deviceScaleFactor":1}),
    );
    assert_eq!(
        run(
            &mut browser,
            r#"
        await frame()
        $('[data-drawer=rail]').click()
        await frame()
        const input=$('dialog .kd-nav-filter input')
        const drawer=$('.kd-dialog[data-view=rail]')
        if (drawer.querySelector('header').getBoundingClientRect().bottom>input.getBoundingClientRect().top) throw Error('drawer filter overlaps heading')
        input.value='shader'
        input.dispatchEvent(new Event('input'))
        await frame()
        const clear=drawer.querySelector('.kd-nav-filter button')
        if(clear.offsetWidth<44 || clear.offsetHeight<44) throw Error('small filter hit area')
        return [visible('dialog [data-page-id="developer/codec/shaders"]'),visible('dialog [aria-current=page]'),drawer.scrollWidth<=drawer.clientWidth+1]
    "#
        ),
        json!([true, false, true])
    );
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}

#[test]
#[ignore = "requires TORA_SERVER and TORA_CHROMIUM"]
fn nested_navigation_page_flags_survive_reader_initialization() {
    let mut browser = Browser::start();
    browser.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":860,"mobile":false,"deviceScaleFactor":1}),
    );
    for enabled in [true, false] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let site = root.join("site");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/index.md"),
            format!("---\nsidebar: {enabled}\ntoc: {enabled}\n---\n# Start\n\n## First"),
        )
        .unwrap();
        if !enabled {
            std::fs::write(root.join("docs/extra.md"), "# Extra").unwrap();
        }
        tora_core::build(root, &site, &Default::default()).unwrap();
        let server = Server::start(&site, None);
        browser.navigate(&server.url);
        let state = run(
            &mut browser,
            r#"
            await frame()
            return [visible('.kd-rail'),visible('.kd-toc'),!!$('.kd-toc a[aria-current]')]
        "#,
        );
        assert_eq!(state, json!([enabled, enabled, enabled]));
    }
    assert!(browser.errors.is_empty(), "{:?}", browser.errors);
}

#[test]
#[ignore = "requires TORA_SERVER and TORA_CHROMIUM"]
fn interactive_guide_steps_and_calculator_on_server_and_local_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let site = temp.path().join("web");
    let offline = temp.path().join("help");
    tora_core::build(&root, &site, &Default::default()).unwrap();
    let out = tora_core::build(
        &root,
        &offline,
        &tora_core::Options {
            help: true,
            ..Default::default()
        },
    )
    .unwrap();
    let path = out
        .pages
        .iter()
        .find(|p| p["id"] == "components" && p["locale"] == "en")
        .unwrap()["url"]
        .as_str()
        .unwrap();
    let server = Server::start(&site, None);
    let mut browser = Browser::start();
    for (lang, width) in [("ko", 320), ("ja", 768), ("en", 1440)] {
        browser.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":890,"mobile":false,"deviceScaleFactor":1}),
        );
        if lang == "en" {
            browser.requests.clear();
            browser.call(
                "Network.emulateNetworkConditions",
                json!({"offline":true,"latency":0,"downloadThroughput":-1,"uploadThroughput":-1}),
            );
            let path = offline.join(path).to_string_lossy().replace('\\', "/");
            let url = format!("file:///{}", path.trim_start_matches('/'));
            let result = browser.call("Page.navigate", json!({"url":url}));
            assert!(result["errorText"].is_null(), "{result}");
            let mut loaded = false;
            for _ in 0..200 {
                let r=browser.call("Runtime.evaluate",json!({"expression":"location.protocol==='file:' && document.readyState==='complete'","returnByValue":true}));
                if r["result"]["value"] == true {
                    loaded = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(loaded, "failed to open offline help");
        } else {
            browser.navigate(&format!(
                "{}{}components/",
                server.url,
                if lang == "ko" { "" } else { "ja/" }
            ));
        }
        let result = run(
            &mut browser,
            r##"
            await wait(()=>$('[data-field=width]')&&$('.tc-control button'),'component initialization')
            const field=name=>$('[data-field="'+name+'"]')
            const state=()=>all('#kd-tutorial [data-step]').map(x=>x.dataset.done).join(' ')
            const write=(key,value)=>{
                const el=field(key)
                el.value=value
                for(const e of ['input','change']) el.dispatchEvent(new Event(e,{bubbles:true}))
            }
            if ($('.tc-head, .tc-practice, .kt-progress button')) throw Error('unexpected block chrome')
            for (const block of all('.tc-panel')) {
                if (!block.getAttribute('aria-label') || getComputedStyle(block).borderTopWidth!=='1px')
                    throw Error('missing outline or accessible name')
                if (block.querySelector('button:not(.tc-tabs button,.tc-actions button,.tc-control button)'))
                    throw Error('unexpected block action')
                if (block.querySelector('.tc-feedback').offsetHeight) throw Error('empty feedback took space')
            }
            if (all('.tc-tabs button').length!==2) throw Error('expected Frame and Sampling')
            const inspector=field('width').closest('.tc-panel')
            if (inspector.offsetHeight>280 || inspector.scrollWidth>inspector.clientWidth+1)
                throw Error('oversized inspector '+inspector.offsetWidth+' × '+inspector.offsetHeight)
            const before=[field('width').value,field('height').value,state(),all('.tc-row[data-focus]').length]
            $('.tc-actions button').click()
            const middle=[state(),visible('[data-field=samples]'),$('.tc-results output').textContent]
            if ($('.tc-feedback').textContent) throw Error('premature feedback')
            write('samples','99')
            const after=[state(),field('samples').value,$('.tc-feedback').innerText.includes('99'),all('.tc-row[data-focus]').length]
            write('samples','4')
            const reopen=state()
            if (!$('.tc-feedback').textContent) throw Error('missing feedback')
            $('.tc-tabs button').click()
            write('width','640')
            write('height','480')
            write('samples','2')
            const restored=[state(),field('width').value,field('samples').value]
            const canvas=$('.tc-panel canvas')
            const first=canvas.toDataURL()
            $('.tc-control button').click()
            const output=field('formula').closest('.tc-panel').querySelector('.tc-results>output')
            const sine=output.textContent.endsWith('0.5')
            write('angle','120')
            const rotated=first!==canvas.toDataURL()
            const solid=canvas.toDataURL()
            field('wire').click()
            const wire=canvas.toDataURL()
            write('opacity','10')
            if (solid===wire || wire===canvas.toDataURL()) throw Error('material controls')
            write('formula','1 0 /')
            $('.tc-control button').click()
            const message=field('formula').closest('.tc-panel').querySelector('.tc-feedback').textContent
            const error=message.includes(({ko:'계산 범위',ja:'計算範囲',en:'Result out of range'})[document.documentElement.lang])
            write('formula','angle pi * 180 / sin')
            write('angle','30')
            write('opacity','100')
            field('wire').click()
            await frame()
            return [before,middle,after,reopen,restored,sine,rotated,error,document.documentElement.scrollWidth<=innerWidth+1]
        "##,
        );
        assert_eq!(
            result,
            json!([
                ["640", "480", "false false", 2],
                ["true false", true, "2073600"],
                ["true true", "8", true, 0],
                "true false",
                ["false false", "640", "2"],
                true,
                true,
                true,
                true
            ]),
            "{lang}"
        );
        assert!(browser.errors.is_empty(), "{:?}", browser.errors);
        if std::env::var_os("TORA_CAPTURE").is_some() {
            use base64::{engine::general_purpose::STANDARD, Engine};
            if let Some(dir) = std::env::var_os("TORA_CHECK_OUTPUT") {
                std::fs::create_dir_all(&dir).unwrap();
                for (name, selector) in [
                    ("inspector", ".tc-panel"),
                    ("mesh", "[data-target=projection]"),
                ] {
                    run(&mut browser,&format!("$('{}').scrollIntoView({{block:'center',behavior:'instant'}});await frame()",selector));
                    let shot = browser.call("Page.captureScreenshot", json!({"format":"png"}));
                    std::fs::write(
                        Path::new(&dir).join(format!("{name}-{lang}.png")),
                        STANDARD.decode(shot["data"].as_str().unwrap()).unwrap(),
                    )
                    .unwrap();
                }
            }
        }
        if lang == "en" {
            assert!(
                !browser
                    .requests
                    .iter()
                    .any(|req| req.contains("http:") || req.contains("https:")),
                "{:?}",
                browser.requests
            )
        }
    }
}
