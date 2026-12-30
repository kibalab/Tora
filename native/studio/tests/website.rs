//! Browser checks against the real nine-page website and its compiled guide.
#[allow(dead_code)]
mod support;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use support::{Browser, Server};

fn capture(b: &mut Browser, name: &str) {
    let Some(folder) = env::var_os("TORA_CAPTURE") else {
        return;
    };
    let folder = if folder == "1" {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results")
    } else {
        PathBuf::from(folder)
    };
    fs::create_dir_all(&folder).unwrap();
    let metrics = b.call("Page.getLayoutMetrics", json!({}));
    let size = &metrics["cssContentSize"];
    let width = b.eval("innerWidth");
    let data = b.call(
        "Page.captureScreenshot",
        json!({
            "format": "png", "captureBeyondViewport": true,
            "clip": {"x":0,"y":0,"width":width,"height":size["height"],"scale":1}
        }),
    );
    fs::write(
        folder.join(format!("website-{name}.png")),
        STANDARD.decode(data["data"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "requires TORA_SERVER, TORA_CHROMIUM and a prepared TORA_SITE"]
fn website_and_guide() {
    let root = env::var_os("TORA_SITE")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results/site"));
    let server = Server::start(&root, None);
    let mut b = Browser::start();
    b.call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source":r#"
        Object.defineProperty(navigator, 'clipboard', {value: {
            writeText: async text => { window.copied = text }
        }})
    "#}),
    );
    for (lang, base) in [("ko", ""), ("en", "en/"), ("ja", "ja/")] {
        b.call("Emulation.setEmulatedMedia",json!({"features":[{"name":"prefers-color-scheme","value":if lang=="en" {"dark"} else {"light"}}]}));
        for (page, slug) in [
            ("home", ""),
            ("showcase", "showcase/"),
            ("releases", "releases/"),
        ] {
            let url = format!("{}{base}{slug}", server.url);
            b.navigate(&url);
            b.eval("document.readyState === 'complete' || new Promise(done => addEventListener('load', () => done(true)))");
            assert_eq!(b.eval("document.documentElement.lang"), lang);
            assert_eq!(b.eval("document.body.dataset.page"), page);
            assert_eq!(
                b.eval("document.querySelector('header nav a').pathname"),
                format!("/docs/{base}")
            );
            assert_eq!(
                b.eval("document.querySelector('link[rel=canonical]').href"),
                format!("https://tora.kiba.red/{base}{slug}")
            );
            assert_eq!(b.eval("document.querySelectorAll('h1').length"), 1);
            assert_eq!(
                b.eval("document.querySelectorAll('.languages a').length"),
                3
            );
            assert_eq!(
                b.eval("document.querySelector('.languages [aria-current]').href"),
                url
            );
            assert_eq!(
                b.eval("document.querySelector('header nav a:last-child').getAttribute('href')"),
                if lang == "ko" {
                    "/downloads/".to_owned()
                } else {
                    format!("/downloads/?lang={lang}")
                }
            );
            for width in [1280, 860, 768, 390, 320] {
                b.call(
                    "Emulation.setDeviceMetricsOverride",
                    json!({
                        "width":width, "height":860, "deviceScaleFactor":1, "mobile":false
                    }),
                );
                let fits = b.eval(r#"document.documentElement.scrollWidth <= innerWidth &&
                    [...document.querySelectorAll('header a,main a,button,input,canvas')].every(el =>
                      !el.getClientRects().length || (el.getBoundingClientRect().left >= 0 && el.getBoundingClientRect().right <= innerWidth + 1))"#);
                assert_eq!(fits, true, "{page} overflow at {width} in {lang}");
                if matches!(width, 1280 | 390) {
                    capture(&mut b, &format!("{lang}-{page}-{width}"));
                }
            }
            // Check links and anchors against real generated HTML. The optional
            // editor and archive mounts are exercised by their own test suites.
            let broken = b.eval(r#"(async () => {
                const broken = []
                for (const a of document.querySelectorAll('a[href]')) {
                    if (a.origin !== location.origin || /^\/(studio|downloads)\//.test(a.pathname)) continue
                    const response = await fetch(a.href)
                    const html = await response.text()
                    if (!response.ok || a.hash && !new DOMParser().parseFromString(html,'text/html').getElementById(a.hash.slice(1)))
                        broken.push(a.href)
                }
                return broken
            })()"#);
            assert_eq!(broken, json!([]), "{lang} {page}");
            if page == "home" {
                b.eval(r#"(async () => {
                    const $ = s => document.querySelector(s)
                    const check = (v,msg) => {if (!v) throw Error(msg)}
                    $('[data-cpu=arm64]').click()
                    $('[data-os=macos]').click()
                    check($('output code').textContent === 'Photo-macOS-universal.dmg','universal build')
                    $('[data-os=windows]').click()
                    check($('[data-choice-link]').search === '?os=windows&cpu=arm64','restore platform')
                    $('[data-template=game]').click()
                    $('.copy').click()
                    await Promise.resolve()
                    check(copied === 'tora create manual --template game --locale ' + document.documentElement.lang + '\ntora edit manual','localized commands')
                    $('[data-themes] summary').click()
                    $('[data-mode=dark]').click()
                    check(localStorage.getItem('tora:theme') === 'dark' && getComputedStyle(document.documentElement).colorScheme === 'dark','theme')
                    $('[data-mode=system]').click()
                    check(!document.documentElement.dataset.theme,'system theme')
                })()"#);
            } else if page == "showcase" {
                b.eval(r#"(() => {
                    const $ = s => document.querySelector(s)
                    const angle = $('[data-field=angle]'), canvas = $('canvas')
                    const before = canvas.toDataURL()
                    angle.value = 60
                    angle.dispatchEvent(new Event('input'))
                    if (before === canvas.toDataURL()) throw Error('3D example did not change')
                    const project = $('[data-api-param=project]')
                    project.value = 'summer trip'
                    project.dispatchEvent(new Event('input'))
                    $('[data-api-lang=python]').click()
                    if (!$('[data-api-sample=python] pre').innerText.includes('summer%20trip')) throw Error('API example did not change')
                })()"#);
            }
        }
    }
    // Check the whole guide's released slug set, including localized pages.
    let count = b.eval(r#"(async () => {
        const pages = await (await fetch('/docs/pages.json')).json()
        let redirects = 0
        for (const page of pages) {
            const old = '/' + page.url.replace(/index\.html$/, '')
            if (['/', '/en/', '/ja/'].includes(old)) continue
            const response = await fetch(old + '?from=bookmark')
            const target = new URL(response.url)
            if (!response.ok || !response.redirected || target.pathname !== '/docs' + old || target.search !== '?from=bookmark')
                throw Error(old + ' resolved to ' + response.url)
            redirects++
        }
        return redirects
    })()"#);
    assert!(count.as_u64().unwrap() >= 63, "{count} old slugs");
    // Let the browser follow both the HTTP redirect and the old home fragment.
    for (old, current) in [
        (
            "en/choices/?os=windows&cpu=arm64#installer",
            "docs/en/choices/?os=windows&cpu=arm64#installer",
        ),
        ("ja/?from=old#create", "docs/ja/?from=old#create"),
    ] {
        let expected = format!("{}{current}", server.url);
        b.call(
            "Page.navigate",
            json!({"url":format!("{}{old}",server.url)}),
        );
        let start = std::time::Instant::now();
        loop {
            let r = b.call(
                "Runtime.evaluate",
                json!({"expression":"location.href","returnByValue":true}),
            );
            if r["result"]["value"] == expected {
                break;
            }
            assert!(start.elapsed().as_secs() < 15, "{r} expected {expected}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    assert!(
        b.requests
            .iter()
            .all(|s| s.starts_with(&format!("GET {}", server.url))),
        "{:?}",
        b.requests
    );
}
