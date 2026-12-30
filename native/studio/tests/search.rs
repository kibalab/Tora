//! Exercise the shipped reader in Chromium, including Korean IME and ranking.
//! No synthetic DOM, dependency installer or browser automation runtime.
#[allow(dead_code)]
mod support;
use serde_json::json;
use support::{Browser, Server};
use tora_core::{compile, Files, Options};

fn fixture(script: &str) -> (tempfile::TempDir, Server) {
    let mut files = Files::new();
    files.insert(
        "tora.yml".into(),
        "locale: en\naliases: [['서비스 계정', 'service account']]\n"
            .as_bytes()
            .to_vec(),
    );
    files.insert("docs/index.md".into(), b"# Manual\n\nFind me".to_vec());
    let mut site = compile(&files, &Options::default()).unwrap();
    let index = site
        .files
        .iter_mut()
        .find(|(k, _)| k.starts_with("assets/search-") && k.ends_with(".js"))
        .unwrap()
        .1;
    *index = script.as_bytes().to_vec();
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("site");
    tora_core::publish(&root, &[], &site.files).unwrap();
    let server = Server::start(&root, None);
    (tmp, server)
}

#[test]
#[ignore = "requires TORA_SERVER and TORA_CHROMIUM"]
fn rank_keyboard_mouse_and_ime() {
    let (_tmp, server) = fixture(
        r#"window.__KD_INDEX=Array.from({length:45},(_,i)=>({
        id:'item-'+i,title:'Page '+(i+1),url:'page-'+i+'/',group:'Guides',description:'Setup instructions'
    }))"#,
    );
    let mut b = Browser::start();
    b.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":390,"height":844,"mobile":false,"deviceScaleFactor":1}),
    );
    b.navigate(&server.url);
    let rank = include_str!("../../../web/rank.js").replace("export function ", "function ");
    let tests = include_str!("support/rank.js");
    b.eval(&format!("(()=>{{{rank}\n{tests}\n}})()"));
    b.eval(r#"(()=>{
      const $=s=>document.querySelector(s)
      const check=(v,name)=>{if(!v)throw Error(name)}
      const key=(el,key,init={})=>el.dispatchEvent(new KeyboardEvent('keydown',{bubbles:true,cancelable:true,key,...init}))
      const count=()=>document.querySelectorAll('.ks-row').length
      const selected=()=>$('.ks-row[aria-selected=true] strong')?.innerText
      let clicked=''
      document.addEventListener('click',e=>{
        const a=e.target.closest('.ks-link')
        if (a) {e.preventDefault(); clicked=a.querySelector('strong').textContent}
      })
      key(document.body,'k',{ctrlKey:true})
      const input=$('.ks-dialog input[type=search]')
      const set=value=>{input.value=value;input.dispatchEvent(new Event('input'))}
      check(input && document.activeElement===input,'Ctrl+K opens the search dialog')
      check(count()===20,'first batch: expected 20 rows, got '+count())
      check($('.ks-caption [role=status]').innerText==='All pages','initial search caption')
      check(!$('.ks-snippet,.ks-actions')&&!$('.ks-footer').getClientRects().length,'mobile density')
      check($('.ks-row').offsetHeight===44,'compact mobile browse target')
      check(document.activeElement===input && getComputedStyle($('.ks-bar > svg')).color!==getComputedStyle($('.ks-bar')).color,'search focus cue')
      const current=$('.ks-row[aria-selected=true]')
      check(getComputedStyle(current).backgroundColor!==getComputedStyle($('.ks-row + .ks-row')).backgroundColor &&
        getComputedStyle(current,'::before').content==='none','selected row background without a stripe')
      document.querySelectorAll('.ks-link')[1].dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse'}))
      check(selected()==='Page 2','pointer selection')
      key(input,'Enter')
      check(clicked==='Page 2','mouse and keyboard select same link')
      key(document.body,'/')
      set('Page')
      for(let n=2;n<=45;n++){
        key(input,'ArrowDown')
        check(selected()==='Page '+n,'keyboard selection '+n+' '+selected())
      }
      key(input,'ArrowDown')
      check(count()===45 && selected()==='Page 1','keyboard wrap')
      input.dispatchEvent(new Event('compositionstart'))
      set('검색')
      key(input,'Enter',{isComposing:true})
      check(count()===45 && input.getClientRects().length,'IME active')
      input.dispatchEvent(new Event('compositionend'))
      check(count()===0,'composition end')
      $('.ks-reset-all').click()
      check(input.value==='','clear all')
      set('Page 2')
      check($('.ks-reset').offsetWidth>=44 && $('.ks-reset').offsetHeight>=44,'search touch target')
      $('.ks-reset').focus()
      $('.ks-reset').click()
      check(input.value==='' && document.activeElement===input && $('.ks-reset').hidden,'clear restores search focus')
      $('.ks-dismiss').click()
      const tools=$('details:has([data-find]) > summary')
      tools.click()
      $('[data-find]').click()
      key($('.ks-find input'),'Escape')
      check(document.activeElement===tools,'restore focus')
    })()"#);
    assert!(b.errors.is_empty(), "{:?}", b.errors);
}

#[test]
#[ignore = "requires TORA_SERVER and TORA_CHROMIUM"]
fn mixed_search_5000_sections() {
    let (_tmp, server) = fixture(include_str!("support/benchmark.js"));
    let mut b = Browser::start();
    b.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1270,"height":800,"mobile":false,"deviceScaleFactor":1}),
    );
    b.navigate(&server.url);
    let stats = b.eval("window.measureSearch()");
    println!(
        "5,000 sections · 17 queries × 10 · open {} ms · first {} ms · warm p50 {} ms · p95 {} ms",
        stats["firstOpen"], stats["firstQuery"], stats["p50"], stats["p95"]
    );
    let top = stats["top"].as_array().unwrap();
    assert_eq!(top.len(), 17);
    for (i, row) in top.iter().take(13).enumerate() {
        let paths = row["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 3, "{row}");
        for path in paths {
            let id = path
                .as_str()
                .unwrap()
                .split('/')
                .find_map(|s| s.parse::<usize>().ok())
                .unwrap();
            assert_eq!(id % 10, i.min(9), "{row}");
        }
    }
    assert!(top[13]["proposal"]
        .as_str()
        .unwrap()
        .contains("openProject"));
    assert_eq!(top[16]["paths"], json!([]));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
}
