//! Optional migration audit. Render a frozen guide with both compilers and
//! compare the resulting layout in a single Chromium profile.
#[allow(dead_code)]
mod support;
use serde_json::{json, Value};
use std::path::Path;
use support::{Browser, Server};

fn geometry(b: &mut Browser, url: &str) -> Value {
    b.navigate(url);
    b.eval(r#"(async()=>{
      if(document.readyState!=='complete')await new Promise(done=>addEventListener('load',done,{once:true}))
      await document.fonts.ready
      await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)))
      if(!document.documentElement.classList.contains('kd-ready')) throw Error("Reader not initialized")
      const box=(s)=>{
        const element=document.querySelector(s)
        if (!element) return null
        const {x,y,width,height}=element.getBoundingClientRect()
        return [x,y,width,height].map(Math.round)
      }
      return {
        brand:box('.kd-brand'),heading:box('.kd-page-head'),toc:box('.kd-toc'),
        article:box('#kd-content'),progress:box('.kd-progress'),search:box('[data-search]'),
        headings:[...document.querySelectorAll('#kd-content h2,#kd-content h3')].map(h=>h.id),
        tables:document.querySelectorAll('#kd-content table').length,
        diagrams:document.querySelectorAll('svg.md-svg').length
      }
    })()"#)
}

#[test]
#[ignore = "requires the 3635c5d web snapshot, TORA_SERVER and TORA_CHROMIUM"]
fn compare_all_pages_desktop_and_mobile() -> Result<(), String> {
    let old =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results/rust-baseline-3635c5d");
    let result = tempfile::tempdir().unwrap();
    let output = result.path().join("dist");
    let built = tora_core::build(
        &old.join("source"),
        &output,
        &tora_core::Options {
            studio: true,
            downloads: true,
            ..Default::default()
        },
    )?;
    assert_eq!(built.pages.len(), 54);
    let before = Server::start(&old.join("web"), None);
    let after = Server::start(&output, None);
    let mut b = Browser::start();
    b.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-reduced-motion","value":"reduce"}]}),
    );
    let mut changes = vec![];
    let mut height_changes = vec![];
    for width in [1440, 390] {
        b.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":860,"deviceScaleFactor":1,"mobile":false}),
        );
        for page in &built.pages {
            let url = page["url"].as_str().unwrap().trim_end_matches("index.html");
            let expected = geometry(&mut b, &format!("{}{url}", before.url));
            let current = geometry(&mut b, &format!("{}{url}", after.url));
            for (key, v) in expected.as_object().unwrap() {
                if *v == current[key] {
                    continue;
                }
                let diff = format!("{width} {url} {key}: {v} -> {}", current[key]);
                if key == "article"
                    && v.as_array().unwrap()[..3] == current[key].as_array().unwrap()[..3]
                {
                    height_changes.push(diff);
                } else {
                    changes.push(diff);
                }
            }
        }
    }
    eprintln!(
        "108 layouts · {} changed properties · {} changed article heights",
        changes.len(),
        height_changes.len()
    );
    for msg in changes.iter().chain(height_changes.iter()).take(20) {
        eprintln!("{msg}");
    }
    assert!(changes.is_empty() && height_changes.is_empty());
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    Ok(())
}
